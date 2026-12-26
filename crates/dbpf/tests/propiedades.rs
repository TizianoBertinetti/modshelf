//! Reglas que se cumplen con cualquier archivo, no solo con los ejemplos: lo que se escribe se vuelve
//! a leer igual, y ningún archivo dañado cierra la app.

use dbpf::*;
use proptest::collection::vec;
use proptest::prelude::*;

type Item = (ResourceKey, Vec<u8>, bool);

fn data() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![vec(any::<u8>(), 0..600), vec(0u8..3, 0..4000)]
}

fn key() -> impl Strategy<Value = ResourceKey> {
    // Pocos valores a propósito: el índice abrevia tipo, grupo e instancia cuando se repiten
    let type_id = prop_oneof![Just(0x034A_EECBu32), any::<u32>()];
    let group = prop_oneof![Just(0u32), any::<u32>()];
    let instance = prop_oneof![0u64..4, any::<u64>()];
    (type_id, group, instance).prop_map(|(t, g, i)| ResourceKey::new(t, g, i))
}

fn resources() -> impl Strategy<Value = Vec<Item>> {
    vec((key(), data(), any::<bool>()), 0..12)
}

fn package_bytes(items: &[Item]) -> Vec<u8> {
    let mut writer = PackageWriter::new();
    for (key, data, zip) in items {
        writer.add(if *zip { RawResource::compressed(*key, data) } else { RawResource::uncompressed(*key, data.clone()) });
    }
    let mut out = std::io::Cursor::new(Vec::new());
    writer.write(&mut out).unwrap();
    out.into_inner()
}

fn open_bytes(bytes: &[u8]) -> (tempfile::TempDir, Result<Package>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.package");
    std::fs::write(&path, bytes).unwrap();
    let package = Package::open(&path);
    (dir, package)
}

/// Números chicos mezclados con cualquier cosa: con bytes al azar casi todo se corta en la cabecera.
fn plausible() -> impl Strategy<Value = Vec<u8>> {
    let word = prop_oneof![
        4 => (0u32..40).prop_map(|n| n.to_le_bytes().to_vec()),
        1 => any::<u32>().prop_map(|n| n.to_le_bytes().to_vec()),
        1 => vec(any::<u8>(), 1..5),
    ];
    vec(word, 0..120).prop_map(|parts| parts.concat())
}

fn read_everything(d: &[u8]) {
    let _ = parse_casp(d);
    let _ = parse_geom(d);
    let _ = parse_smod(d);
    let _ = parse_bond(d);
    let _ = parse_dmap(d);
    if let Some(rcol) = parse_rcol(d) {
        for chunk in 0..4 {
            let _ = object_meshes(&rcol, chunk, None, 0);
            let _ = object_states(&rcol, chunk, None);
        }
    }
    let _ = parse_rig(d).map(|rig| rig.world());
    let _ = parse_tone(d);
    let _ = parse_stbl(d);
    let _ = texture_refs(d);
    for type_id in [IMG_TYPE, RLE2_TYPE, LRLE_TYPE] {
        let _ = decode_texture(type_id, d);
    }
}

fn check_contents(package: &mut Package, wanted: &[&Item]) -> std::result::Result<(), TestCaseError> {
    let entries = package.entries().to_vec();
    prop_assert_eq!(entries.len(), wanted.len());
    for (entry, (key, data, _)) in entries.iter().zip(wanted) {
        prop_assert_eq!(entry.key, *key);
        prop_assert_eq!(&package.read(entry).unwrap(), data);
    }
    Ok(())
}

proptest! {
    #[test]
    fn what_is_written_reads_back_the_same(items in resources()) {
        let (_dir, package) = open_bytes(&package_bytes(&items));
        check_contents(&mut package.unwrap(), &items.iter().collect::<Vec<_>>())?;
    }

    #[test]
    fn filtering_keeps_exactly_what_was_asked(items in resources(), keep in vec(any::<bool>(), 12)) {
        let (dir, package) = open_bytes(&package_bytes(&items));
        let out = dir.path().join("y.package");
        let mut answers = keep.iter();
        copy_filtered(&mut package.unwrap(), |_| *answers.next().unwrap(), &out).unwrap();
        let wanted: Vec<_> = items.iter().zip(&keep).filter(|(_, k)| **k).map(|(item, _)| item).collect();
        check_contents(&mut Package::open(&out).unwrap(), &wanted)?;
    }

    #[test]
    fn a_damaged_package_never_closes_the_app(
        items in resources(),
        hits in vec((any::<prop::sample::Index>(), any::<u8>()), 1..12),
        cut in proptest::option::of(any::<prop::sample::Index>()),
    ) {
        let mut bytes = package_bytes(&items);
        for (at, value) in hits {
            let at = at.index(bytes.len());
            bytes[at] = value;
        }
        if let Some(cut) = cut {
            bytes.truncate(cut.index(bytes.len()));
        }
        let (_dir, package) = open_bytes(&bytes);
        if let Ok(mut package) = package {
            for entry in package.entries().to_vec() {
                let _ = package.read(&entry).map(|data| read_everything(&data));
            }
        }
    }

    #[test]
    fn any_resource_is_read_or_rejected(d in prop_oneof![plausible(), vec(any::<u8>(), 0..400)]) {
        read_everything(&d);
    }

    #[test]
    fn what_comes_out_has_the_declared_size(
        d in data(),
        len in 0u64..5000,
        kind in prop::sample::select(vec![Compression::None, Compression::Zlib, Compression::Internal, Compression::Streamable]),
    ) {
        if let Ok(out) = decompress(&d, kind, len) {
            prop_assert_eq!(out.len() as u64, len);
        }
    }

    #[test]
    fn refpack_never_reads_outside(body in vec(any::<u8>(), 0..300), len in 0u32..3000) {
        let mut d = vec![0x10, 0xFB];
        d.extend_from_slice(&len.to_be_bytes()[1..]);
        d.extend(body);
        if let Ok(out) = decompress(&d, Compression::Internal, len as u64) {
            prop_assert_eq!(out.len(), len as usize);
        }
    }
}

#[test]
fn el_ultimo_byte_cuenta_y_uno_de_mas_no() {
    let key = ResourceKey::new(0x034A_EECB, 0, 1);
    let whole = package_bytes(&[(key, b"un recurso".to_vec(), false)]);
    let (_dir, package) = open_bytes(&whole);
    let mut package = package.unwrap();
    assert_eq!(package.file_len(), whole.len() as u64);
    let entry = package.entries()[0].clone();
    assert_eq!(package.read(&entry).unwrap(), b"un recurso");

    // El índice termina justo donde termina el archivo: con un byte menos ya no entra
    let (_dir, cut) = open_bytes(&whole[..whole.len() - 1]);
    assert!(matches!(cut, Err(Error::BadIndex(_))));

    // Un recurso puede llegar hasta el último byte, pero no pasarse
    let mut last = entry.clone();
    last.offset = whole.len() as u64 - last.disk_size as u64;
    assert_eq!(package.read_raw(&last).unwrap().len(), last.disk_size as usize);
    last.offset += 1;
    assert!(matches!(package.read_raw(&last), Err(Error::OutOfBounds { .. })));

    // Una cantidad inventada se rechaza antes de reservar memoria
    let mut lying = whole.clone();
    lying[36..40].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(open_bytes(&lying).1, Err(Error::BadIndex(_))));
}
