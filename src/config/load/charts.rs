//! `treemap` section of the config file.

use crate::config::TreemapConfig;
use crate::config::file::TreemapConfigFile;

pub(super) fn apply_treemap(treemap: &mut TreemapConfig, mut file: TreemapConfigFile) {
    set_each_if_given!(treemap from file:
        render_mode,
        width,
        height,
        padding,
        gap,
        label_padding_x,
        label_padding_y,
        min_label_area,
        error_message,
        error_version,
        error_viewbox_width,
        error_viewbox_height,
        error_render_width,
        error_render_height,
        error_text_x,
        error_text_y,
        error_text_size,
        error_version_x,
        error_version_y,
        error_version_size,
        icon_scale,
        icon_tx,
        icon_ty,
    );
}
