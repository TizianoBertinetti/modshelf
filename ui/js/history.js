/* ============================== Historial y deshacer ==============================
 * La lista vive en disco (la escribe el backend con cada cambio), así que sigue después de cerrar
 * la app. Acá solo está la secuencia: qué toca deshacer y qué avisar. No toca el DOM, para poder
 * probarse solo (tests/ui/history.test.mjs).
 */

/** El cambio que toca deshacer: el más nuevo que no se deshizo (la lista viene del más nuevo al más viejo). */
export const pendingTop = entries => entries.find(e => !e.undone) || null;

export function createHistory({ invoke, blocked, toast, showLibrary, onChange, confirm }) {
  const h = {
    entries: [],
    busy: false,
    /** El último cambio que no se pudo deshacer: el Historial ofrece sacarlo de la lista. */
    failedId: null,

    async refresh() {
      try { h.entries = await invoke("history_list"); }
      catch (e) { h.entries = []; toast("No se pudo leer el historial: " + e); }
      onChange?.();
    },

    /** Después de un cambio: true si quedó anotado (y entonces se puede ofrecer «Deshacer»). */
    async recorded() {
      const before = h.entries[0]?.id ?? 0;
      await h.refresh();
      const ok = (h.entries[0]?.id ?? 0) > before;
      if (!ok) toast("El cambio se hizo, pero no se pudo anotar en el Historial. Las copias están en Modshelf_Backups.");
      return ok;
    },

    /**
     * Deshace el último cambio. Espera el resultado: si falla, avisa y el cambio queda en la lista.
     * Si es de una sesión anterior o sus archivos cambiaron, primero pide confirmación y no toca
     * nada: `confirm` vuelve a llamar con el número del cambio aceptado.
     */
    async undo(confirmed) {
      if (h.busy) return false;
      const top = pendingTop(h.entries);
      if (!top) { toast("No hay nada para deshacer"); return false; }
      if (blocked()) return false;
      h.busy = true;
      onChange?.();
      let ok = false;
      try {
        if (confirmed !== top.id) {
          const check = await invoke("history_check", { id: top.id });
          if (check.previousSession || check.changed) { confirm(top, check); return false; }
        }
        const r = await invoke("history_undo", { id: top.id });
        ok = true;
        h.failedId = null;
        showLibrary(r.library);
        toast(r.skipped ? `Deshecho: ${top.label}. Algunos archivos ya no estaban y se saltearon.` : `Deshecho: ${top.label}`);
      } catch (e) {
        h.failedId = top.id;
        toast(`No se pudo deshacer: ${e}. El cambio sigue en el Historial.`);
      } finally {
        h.busy = false;
        await h.refresh();
      }
      return ok;
    },

    /** Saca un cambio de la lista sin tocar archivos. */
    async discard(id) {
      try { await invoke("history_discard", { id }); h.failedId = null; }
      catch (e) { toast("No se pudo quitar del Historial: " + e); }
      await h.refresh();
    },
  };
  return h;
}
