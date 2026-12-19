use std::collections::HashMap;
use crate::{col, kv};

pub fn render(c: &HashMap<String, String>, cfg: &HashMap<String, String>) -> String {
    let (pri, on_pri) = (col(c, "primary", "#cba6f7"), col(c, "on_primary", "#11111b"));
    let (t0, t1, t2, t3) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container_low", "#181825"), col(c, "surface_container", "#1e1e2e"), col(c, "surface_container_high", "#313244"));
    let (brd, fg, dim) = (col(c, "outline_variant", "#585b70"), col(c, "on_surface", "#cdd6f4"), col(c, "on_surface_variant", "#bac2de"));
    let (win_r, card_r, btn_r) = (kv(cfg, "app_win_r", 10), kv(cfg, "app_card_r", 10), kv(cfg, "app_btn_r", 8));
    let (bw, pop_r, pop_bw, sb_w, sb_r) = (kv(cfg, "app_bw", 1), kv(cfg, "pop_r", 10), kv(cfg, "pop_bw", 1), kv(cfg, "app_sb", 6), kv(cfg, "app_sb_r", 99));

    format!(
"window, .background {{ background-color: {t0}; color: {fg}; }}
decoration, window.csd {{ border-radius: {win_r}px; background-color: transparent; }}
menu decoration, .menu decoration, .context-menu decoration, popover decoration, tooltip decoration {{ background-color: transparent; background-image: none; border: none; box-shadow: none; }}
paned > separator {{ min-width: 1px; min-height: 1px; background-color: alpha({brd}, 0.30); }}
headerbar, .titlebar, toolbar, .primary-toolbar, menubar {{ background-color: {t0}; background-image: none; color: {fg}; border-bottom: {bw}px solid alpha({brd}, 0.32); box-shadow: none; padding: 6px 12px; }}
headerbar button.titlebutton {{ min-width: 24px; min-height: 24px; padding: 0; margin: 0 3px; border-radius: 999px; background: alpha({fg}, 0.08); border: none; }}
headerbar button.titlebutton:hover {{ background: {pri}; color: {on_pri}; }}
menubar > menuitem {{ padding: 4px 10px; margin: 0 3px; border-radius: {btn_r}px; }}
menubar > menuitem:hover {{ background-color: alpha({pri}, 0.14); color: {pri}; }}
.view, textview, iconview, treeview {{ background-color: {t1}; color: {fg}; }}
iconview, .view {{ padding: 10px; }}
.view:selected, treeview:selected, iconview:selected, flowboxchild:selected, row:selected {{ background-color: alpha({pri}, 0.14); color: {pri}; font-weight: 700; border-radius: {btn_r}px; background-clip: padding-box; }}
treeview header button {{ background-color: {t2}; border: none; border-bottom: {bw}px solid alpha({brd}, 0.35); border-right: {bw}px solid alpha({brd}, 0.25); border-radius: 0; padding: 5px 10px; margin: 0; font-weight: 700; }}
.sidebar, placessidebar, stacksidebar {{ background-color: {t0}; color: {fg}; border: none; }}
placessidebar scrolledwindow, placessidebar viewport, placessidebar .frame, scrolledwindow.frame {{ border: none; box-shadow: none; background: transparent; }}
placessidebar list, stacksidebar list, list.sidebar {{ background: transparent; padding: 8px 10px; }}
placessidebar row, placessidebar row.sidebar-row, stacksidebar row, .sidebar row {{ min-height: 30px; padding: 5px 10px; margin: 2px 4px; border-radius: {btn_r}px; border-left: 3px solid transparent; }}
placessidebar row image, .sidebar row image {{ margin-right: 10px; }}
placessidebar row:hover, stacksidebar row:hover, .sidebar row:hover {{ background-color: alpha({fg}, 0.06); }}
placessidebar row:selected, stacksidebar row:selected, .sidebar row:selected {{ background-color: alpha({pri}, 0.12); color: {pri}; border-left: 3px solid {pri}; font-weight: 700; background-clip: padding-box; }}
frame > border, .frame, .card {{ background-color: {t2}; border-radius: {card_r}px; border: {bw}px solid alpha({brd}, 0.40); background-clip: padding-box; }}
.path-bar {{ margin-left: 10px; background-color: {t2}; border-radius: {btn_r}px; padding: 2px 4px; border: {bw}px solid alpha({brd}, 0.35); }}
.path-bar button {{ padding: 4px 10px; margin: 1px 2px; border-radius: {btn_r}px; background-color: transparent; border: none; }}
.path-bar button:checked, .path-bar button.current-dir {{ background-color: alpha({pri}, 0.14); color: {pri}; font-weight: 700; }}
notebook > header {{ background-color: {t0}; border-bottom: {bw}px solid alpha({brd}, 0.32); padding: 8px 14px; }}
notebook > header tab {{ padding: 6px 14px; margin: 2px 5px; border-radius: {btn_r}px; color: {dim}; background: transparent; border: none; }}
notebook > header tab:hover {{ background-color: alpha({fg}, 0.06); color: {fg}; }}
notebook > header tab:checked {{ background-color: alpha({pri}, 0.14); color: {pri}; font-weight: 700; background-clip: padding-box; }}
notebook > stack {{ padding: 12px; background-color: {t1}; }}
dialog > box, messagedialog > box {{ padding: 14px 16px; }}
dialog .dialog-action-area, dialog actionbar, actionbar {{ padding: 10px 14px; border-top: {bw}px solid alpha({brd}, 0.25); }}
dialog .dialog-action-area button, actionbar button {{ margin: 0 5px; }}
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background {{ background-color: {t2}; background-image: none; color: {fg}; border: {pop_bw}px solid alpha({brd}, 0.60); border-radius: {pop_r}px; background-clip: padding-box; padding: 6px; box-shadow: none; }}
menuitem, modelbutton, popover listview > row, popover list > row {{ border-radius: {btn_r}px; padding: 5px 12px; margin: 2px 4px; min-height: 24px; }}
menuitem:hover, modelbutton:hover, popover listview > row:hover, popover list > row:hover, popover listview > row:selected {{ background-color: alpha({pri}, 0.14); color: {pri}; font-weight: 700; background-clip: padding-box; }}
statusbar {{ background-color: {t0}; border-top: {bw}px solid alpha({brd}, 0.28); padding: 6px 14px; min-height: 28px; color: {dim}; }}
statusbar frame, statusbar frame > border {{ border: none; box-shadow: none; background: transparent; padding: 0; }}
scrollbar slider {{ background-color: alpha({fg}, 0.25); border-radius: {sb_r}px; min-width: {sb_w}px; min-height: {sb_w}px; }}
scrollbar slider:hover {{ background-color: {pri}; }}
XfdesktopWindow, XfdesktopWindow > *, .xfdesktop-icon-view, NemoDesktopWindow, .nemo-desktop .view {{ background-color: transparent; background-image: none; }}"
    )
}
