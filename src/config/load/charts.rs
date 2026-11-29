//! `treemap` section of the config file.

use crate::config::Config;
use crate::config::file::TreemapConfigFile;

pub(super) fn apply_treemap(config: &mut Config, treemap: TreemapConfigFile) {
    if let Some(v) = treemap.render_mode {
        config.layout.treemap.render_mode = v;
    }
    if let Some(v) = treemap.width {
        config.layout.treemap.width = v;
    }
    if let Some(v) = treemap.height {
        config.layout.treemap.height = v;
    }
    if let Some(v) = treemap.padding {
        config.layout.treemap.padding = v;
    }
    if let Some(v) = treemap.gap {
        config.layout.treemap.gap = v;
    }
    if let Some(v) = treemap.label_padding_x {
        config.layout.treemap.label_padding_x = v;
    }
    if let Some(v) = treemap.label_padding_y {
        config.layout.treemap.label_padding_y = v;
    }
    if let Some(v) = treemap.min_label_area {
        config.layout.treemap.min_label_area = v;
    }
    if let Some(v) = treemap.error_message {
        config.layout.treemap.error_message = v;
    }
    if let Some(v) = treemap.error_version {
        config.layout.treemap.error_version = v;
    }
    if let Some(v) = treemap.error_viewbox_width {
        config.layout.treemap.error_viewbox_width = v;
    }
    if let Some(v) = treemap.error_viewbox_height {
        config.layout.treemap.error_viewbox_height = v;
    }
    if let Some(v) = treemap.error_render_width {
        config.layout.treemap.error_render_width = v;
    }
    if treemap.error_render_height.is_some() {
        config.layout.treemap.error_render_height = treemap.error_render_height;
    }
    if let Some(v) = treemap.error_text_x {
        config.layout.treemap.error_text_x = v;
    }
    if let Some(v) = treemap.error_text_y {
        config.layout.treemap.error_text_y = v;
    }
    if let Some(v) = treemap.error_text_size {
        config.layout.treemap.error_text_size = v;
    }
    if let Some(v) = treemap.error_version_x {
        config.layout.treemap.error_version_x = v;
    }
    if let Some(v) = treemap.error_version_y {
        config.layout.treemap.error_version_y = v;
    }
    if let Some(v) = treemap.error_version_size {
        config.layout.treemap.error_version_size = v;
    }
    if let Some(v) = treemap.icon_scale {
        config.layout.treemap.icon_scale = v;
    }
    if let Some(v) = treemap.icon_tx {
        config.layout.treemap.icon_tx = v;
    }
    if let Some(v) = treemap.icon_ty {
        config.layout.treemap.icon_ty = v;
    }
}
