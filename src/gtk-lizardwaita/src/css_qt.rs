use std::collections::HashMap;
use crate::{col, kv};

pub fn render(c: &HashMap<String, String>, cfg: &HashMap<String, String>) -> String {
    let (pri, err) = (col(c, "primary", "#cba6f7"), col(c, "error", "#f38ba8"));
    let (t0, t1, t2, t3, t4) = (col(c, "surface_container_lowest", "#11111b"), col(c, "surface_container_low", "#181825"), col(c, "surface_container", "#1e1e2e"), col(c, "surface_container_high", "#313244"), col(c, "surface_container_highest", "#45475a"));
    let (brd, fg, dim) = (col(c, "outline_variant", "#585b70"), col(c, "on_surface", "#cdd6f4"), col(c, "on_surface_variant", "#bac2de"));
    let (card_r, btn_r) = (kv(cfg, "app_card_r", 10), kv(cfg, "app_btn_r", 8));
    let (pad, sb_w, sb_r, pop_r) = (kv(cfg, "app_pad", 8), kv(cfg, "app_sb", 6), kv(cfg, "app_sb_r", 99), kv(cfg, "pop_r", 10));
    let pv = (pad / 2).max(4);

    format!(
"QWidget {{ background-color: {t0}; color: {fg}; selection-background-color: {t3}; selection-color: {pri}; }}
QMainWindow, QDialog {{ background-color: {t0}; }}
QToolBar, QMenuBar {{ background-color: {t0}; border: none; border-bottom: 1px solid {brd}; padding: 6px 12px; spacing: 6px; }}
QMenuBar::item {{ padding: 4px 10px; border-radius: {btn_r}px; margin: 2px; }}
QMenuBar::item:selected {{ background-color: {t3}; color: {pri}; font-weight: bold; }}
QAbstractItemView, QTextEdit, QPlainTextEdit, QScrollArea {{ background-color: {t1}; border: none; border-radius: {card_r}px; }}
QAbstractItemView::item {{ padding: 5px 10px; border-radius: {btn_r}px; }}
QAbstractItemView::item:selected {{ background-color: {t3}; color: {pri}; font-weight: bold; }}
QFrame, QGroupBox {{ background-color: {t2}; border: none; border-radius: {card_r}px; padding: {pad}px; margin: 4px; }}
QPushButton, QToolButton {{ background-color: {t3}; color: {fg}; border: none; border-radius: {btn_r}px; padding: {pv}px {pad}px; margin: 3px 4px; }}
QPushButton:hover, QToolButton:hover {{ background-color: {t4}; }}
QPushButton:checked, QPushButton:default {{ background-color: {t3}; color: {pri}; font-weight: bold; }}
QPushButton[destructive=\"true\"] {{ color: {err}; }}
QLineEdit, QComboBox, QSpinBox {{ background-color: {t2}; color: {fg}; border: 1px solid transparent; border-radius: {btn_r}px; padding: {pv}px {pad}px; margin: 2px 3px; }}
QLineEdit:focus, QComboBox:focus, QSpinBox:focus {{ background-color: {t3}; border-color: {pri}; }}
QComboBox QAbstractItemView {{ background-color: {t2}; border: 1px solid {brd}; border-radius: {pop_r}px; padding: 5px; }}
QTabWidget::pane {{ border: none; border-radius: {card_r}px; padding: 8px; background-color: {t1}; }}
QTabBar::tab {{ background: transparent; color: {dim}; padding: 6px 14px; margin: 2px 4px; border-radius: {btn_r}px; border: none; }}
QTabBar::tab:selected {{ background-color: {t3}; color: {pri}; font-weight: bold; }}
QMenu {{ background-color: {t2}; border: 1px solid {brd}; border-radius: {pop_r}px; padding: 6px; }}
QMenu::item {{ padding: 5px 14px; margin: 2px 4px; border-radius: {btn_r}px; }}
QMenu::item:selected {{ background-color: {t3}; color: {pri}; font-weight: bold; }}
QStatusBar {{ background-color: {t0}; border-top: 1px solid {brd}; padding: 5px 12px; color: {dim}; }}
QScrollBar:vertical {{ background: transparent; width: {sb_w}px; margin: 2px; }}
QScrollBar:horizontal {{ background: transparent; height: {sb_w}px; margin: 2px; }}
QScrollBar::handle {{ background: {t3}; border-radius: {sb_r}px; min-height: 24px; }}
QScrollBar::handle:hover {{ background: {pri}; }}
QScrollBar::add-line, QScrollBar::sub-line {{ width: 0; height: 0; }}"
    )
}
