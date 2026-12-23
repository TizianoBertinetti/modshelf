/* Aplica la apariencia guardada antes de dibujar el cuerpo (sin parpadeo). */
(function(){
  var def={theme:"light",accent:"shu",textScale:100,density:"comfortable",thumbSize:"md",titleFont:"century",reduceMotion:false,ui:"simple",libBy:"type",startView:"home"};
  var cfg={};
  try{
    var raw=localStorage.getItem("modshelf-apariencia");
    if(raw){cfg=JSON.parse(raw)||{};}
    else{
      var old=localStorage.getItem("modshelf-theme");
      if(old==="light"||old==="dark")cfg.theme=old;
    }
  }catch(e){}
  var accents=["shu","ai","tokiwa","yamabuki","fuji","sakura"];
  var a={
    theme:(cfg.theme==="light"||cfg.theme==="dark"||cfg.theme==="system")?cfg.theme:def.theme,
    accent:accents.indexOf(cfg.accent)>=0?cfg.accent:def.accent,
    textScale:Math.min(150,Math.max(80,Math.round(Number(cfg.textScale)||def.textScale))),
    density:(cfg.density==="compact"||cfg.density==="comfortable")?cfg.density:def.density,
    thumbSize:(cfg.thumbSize==="sm"||cfg.thumbSize==="md"||cfg.thumbSize==="lg")?cfg.thumbSize:def.thumbSize,
    titleFont:(cfg.titleFont==="century"||cfg.titleFont==="segoe")?cfg.titleFont:def.titleFont,
    reduceMotion:!!cfg.reduceMotion,
    ui:cfg.ui==="advanced"?"advanced":"simple",
    libBy:cfg.libBy==="folder"?"folder":"type",
    startView:["home","explorer","conflicts","tray","catalog"].indexOf(cfg.startView)>=0?cfg.startView:"home",
    notifyDl:cfg.notifyDl!==false,
    preThumbs:cfg.preThumbs!==false,
    updateCheck:cfg.updateCheck!==false,
    lang:cfg.lang==="en"?"en":"es"
  };
  var resolved=a.theme==="system"?(window.matchMedia&&window.matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light"):a.theme;
  var d=document.documentElement;
  d.dataset.theme=resolved;
  d.dataset.accent=a.accent;
  d.dataset.density=a.density;
  d.dataset.titleFont=a.titleFont;
  d.dataset.reduceMotion=a.reduceMotion?"1":"0";
  d.dataset.ui=a.ui;
  d.lang=a.lang;
  d.style.setProperty("--text-scale",String(a.textScale/100));
  window.__APAR_INIT=a;
})();
