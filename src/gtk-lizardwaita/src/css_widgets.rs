use std::collections::HashMap;
use crate::{col, kv};

pub fn render(c: &HashMap<String, String>, cfg: &HashMap<String, String>) -> String {
    let (pri, on_pri) = (col(c, "primary", "#cba6f7"), col(c, "on_primary", "#11111b"));
    let (err, on_err) = (col(c, "error", "#f38ba8"), col(c, "on_error", "#11111b"));
    let (t0, t2, t3, t4) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container", "#1e1e2e"), col(c, "surface_container_high", "#313244"), col(c, "surface_container_highest", "#45475a"));
    let (brd, fg, dim) = (col(c, "outline_variant", "#585b70"), col(c, "on_surface", "#cdd6f4"), col(c, "on_surface_variant", "#bac2de"));
    let (btn_r, pad) = (kv(cfg, "app_btn_r", 8), kv(cfg, "app_pad", 8));
    let pv = (pad / 2).max(4);

    format!(
"button {{ background-color: {t3}; background-image: none; color: {fg}; border: none; border-radius: {btn_r}px; background-clip: padding-box; padding: {pv}px {pad}px; margin: 3px 4px; min-height: 28px; box-shadow: none; outline: none; transition: all 140ms ease; }}
button:hover {{ background-color: {t4}; color: {fg}; box-shadow: none; }}
button:active {{ background-color: alpha({pri}, 0.24); color: {pri}; }}
button:checked {{ background-color: alpha({pri}, 0.16); color: {pri}; font-weight: 700; }}
button:disabled {{ opacity: 0.42; }}
button.flat, toolbar button, headerbar button:not(.suggested-action):not(.destructive-action) {{ background-color: transparent; border: none; box-shadow: none; padding: 4px 8px; margin: 2px 3px; }}
button.flat:hover, toolbar button:hover, headerbar button:not(.suggested-action):not(.destructive-action):hover {{ background-color: alpha({fg}, 0.09); }}
button.image-button {{ min-width: 28px; min-height: 28px; padding: 4px 7px; }}
button.circular {{ border-radius: 999px; }}
button.suggested-action {{ background-color: {pri}; color: {on_pri}; font-weight: 700; }}
button.suggested-action:hover {{ background-color: alpha({pri}, 0.85); color: {on_pri}; }}
button.destructive-action {{ background-color: {err}; color: {on_err}; font-weight: 700; }}
button.destructive-action:hover {{ background-color: alpha({err}, 0.85); color: {on_err}; }}
.linked > button, .linked > entry {{ margin: 0 3px; border-radius: {btn_r}px; border: none; box-shadow: none; }}
entry, spinbutton, searchbar > revealer > box {{ background-color: {t2}; color: {fg}; border: 1px solid transparent; border-radius: {btn_r}px; background-clip: padding-box; padding: {pv}px {pad}px; margin: 2px 3px; min-height: 28px; box-shadow: none; }}
entry:focus, spinbutton:focus-within {{ background-color: {t3}; border-color: {pri}; box-shadow: none; }}
entry selection {{ background-color: alpha({pri}, 0.24); color: {pri}; }}
spinbutton button {{ min-width: 24px; min-height: 24px; padding: 2px 6px; margin: 1px 2px; background-color: transparent; border: none; }}
spinbutton button:hover {{ background-color: alpha({pri}, 0.16); color: {pri}; }}
combobox button.combo, dropdown > button {{ background-color: {t3}; color: {fg}; border: none; border-radius: {btn_r}px; background-clip: padding-box; padding: {pv}px {pad}px; margin: 2px 3px; min-height: 28px; box-shadow: none; }}
combobox button.combo:hover, dropdown > button:hover {{ background-color: {t4}; color: {pri}; }}
switch {{ background-color: {t3}; border: none; border-radius: 999px; min-width: 42px; min-height: 22px; margin: 2px 4px; box-shadow: none; }}
switch:checked {{ background-color: {pri}; }}
switch slider {{ background-color: {fg}; border: none; border-radius: 999px; min-width: 16px; min-height: 16px; margin: 3px; box-shadow: none; }}
switch:checked slider {{ background-color: {on_pri}; }}
check, radio {{ background-color: {t3}; border: none; min-width: 16px; min-height: 16px; margin-right: 6px; box-shadow: none; }}
check {{ border-radius: 5px; }} radio {{ border-radius: 999px; }}
check:checked, radio:checked {{ background-color: {pri}; color: {on_pri}; }}
check:checked {{ -gtk-icon-source: -gtk-icontheme(\"object-select-symbolic\"); }}
radio:checked {{ -gtk-icon-source: -gtk-icontheme(\"bullet-symbolic\"); }}
scale trough, progressbar trough {{ background-color: {t3}; border: none; border-radius: 999px; min-height: 6px; min-width: 6px; }}
scale highlight, progressbar progress {{ background-color: {pri}; border-radius: 999px; }}
scale slider {{ background-color: {pri}; border: 2px solid {t0}; border-radius: 999px; min-width: 15px; min-height: 15px; margin: -5px; box-shadow: none; }}
label.dim-label {{ color: {dim}; }}
separator {{ background-color: alpha({brd}, 0.22); min-width: 1px; min-height: 1px; }}"
    )
}
