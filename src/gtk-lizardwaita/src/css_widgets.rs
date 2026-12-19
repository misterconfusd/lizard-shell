use std::collections::HashMap;
use crate::{col, kv};

pub fn render(c: &HashMap<String, String>, cfg: &HashMap<String, String>) -> String {
    let (pri, on_pri) = (col(c, "primary", "#cba6f7"), col(c, "on_primary", "#11111b"));
    let (err, on_err) = (col(c, "error", "#f38ba8"), col(c, "on_error", "#11111b"));
    let (t0, t2, t3, t4) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container", "#1e1e2e"), col(c, "surface_container_high", "#313244"), col(c, "surface_container_highest", "#45475a"));
    let (brd, fg, dim) = (col(c, "outline_variant", "#585b70"), col(c, "on_surface", "#cdd6f4"), col(c, "on_surface_variant", "#bac2de"));
    let (btn_r, bw, pad) = (kv(cfg, "app_btn_r", 8), kv(cfg, "app_bw", 1), kv(cfg, "app_pad", 8));
    let pv = (pad / 2).max(4);

    format!(
"button {{ background-color: {t2}; background-image: none; color: {fg}; border: {bw}px solid alpha({brd}, 0.50); border-radius: {btn_r}px; background-clip: padding-box; padding: {pv}px {pad}px; margin: 3px 4px; min-height: 28px; box-shadow: none; transition: all 140ms ease; }}
button:hover {{ background-color: {t3}; border-color: alpha({pri}, 0.70); color: {fg}; }}
button:active {{ background-color: {t4}; border-color: {pri}; }}
button:checked {{ background-color: alpha({pri}, 0.16); color: {pri}; border-color: {pri}; font-weight: 700; }}
button:disabled {{ opacity: 0.45; }}
button.flat, toolbar button, headerbar button:not(.suggested-action):not(.destructive-action) {{ background-color: transparent; border-color: transparent; padding: 4px 8px; margin: 2px 3px; }}
button.flat:hover, toolbar button:hover, headerbar button:not(.suggested-action):not(.destructive-action):hover {{ background-color: alpha({fg}, 0.08); border-color: alpha({brd}, 0.35); }}
button.image-button {{ min-width: 28px; min-height: 28px; padding: 4px 7px; }}
button.circular {{ border-radius: 999px; }}
button.suggested-action {{ background-color: alpha({pri}, 0.18); color: {pri}; border-color: {pri}; font-weight: 700; }}
button.suggested-action:hover {{ background-color: {pri}; color: {on_pri}; }}
button.destructive-action {{ background-color: alpha({err}, 0.16); color: {err}; border-color: {err}; font-weight: 700; }}
button.destructive-action:hover {{ background-color: {err}; color: {on_err}; }}
.linked > button, .linked > entry {{ margin: 0 2px; border-radius: {btn_r}px; }}
entry, spinbutton, searchbar > revealer > box {{ background-color: {t2}; color: {fg}; border: {bw}px solid alpha({brd}, 0.50); border-radius: {btn_r}px; background-clip: padding-box; padding: {pv}px {pad}px; margin: 2px 3px; min-height: 28px; box-shadow: none; }}
entry:focus, spinbutton:focus-within {{ border-color: {pri}; box-shadow: 0 0 0 2px alpha({pri}, 0.22); }}
entry selection {{ background-color: alpha({pri}, 0.28); color: {pri}; }}
spinbutton button {{ min-width: 24px; min-height: 24px; padding: 2px 6px; margin: 1px 2px; background-color: transparent; border: none; }}
spinbutton button:hover {{ background-color: alpha({pri}, 0.16); color: {pri}; }}
combobox button.combo, dropdown > button {{ background-color: {t2}; color: {fg}; border: {bw}px solid alpha({brd}, 0.50); border-radius: {btn_r}px; background-clip: padding-box; padding: {pv}px {pad}px; margin: 2px 3px; min-height: 28px; }}
combobox button.combo:hover, dropdown > button:hover {{ border-color: {pri}; background-color: {t3}; }}
switch {{ background-color: {t3}; border: {bw}px solid alpha({brd}, 0.55); border-radius: 999px; background-clip: padding-box; min-width: 42px; min-height: 22px; margin: 2px 4px; }}
switch:checked {{ background-color: {pri}; border-color: {pri}; }}
switch slider {{ background-color: {fg}; border-radius: 999px; min-width: 16px; min-height: 16px; margin: 2px; }}
switch:checked slider {{ background-color: {on_pri}; }}
check, radio {{ background-color: {t2}; border: 1.5px solid alpha({brd}, 0.65); min-width: 16px; min-height: 16px; margin-right: 6px; }}
check {{ border-radius: 5px; }} radio {{ border-radius: 999px; }}
check:checked, radio:checked {{ background-color: {pri}; border-color: {pri}; color: {on_pri}; }}
check:checked {{ -gtk-icon-source: -gtk-icontheme(\"object-select-symbolic\"); }}
radio:checked {{ -gtk-icon-source: -gtk-icontheme(\"bullet-symbolic\"); }}
scale trough, progressbar trough {{ background-color: {t3}; border-radius: 999px; min-height: 6px; min-width: 6px; }}
scale highlight, progressbar progress {{ background-color: {pri}; border-radius: 999px; }}
scale slider {{ background-color: {pri}; border: 2px solid {t0}; border-radius: 999px; min-width: 15px; min-height: 15px; margin: -5px; }}
label.dim-label {{ color: {dim}; }}"
    )
}
