//! Copying the values a config file gives onto a [`Config`](crate::config::Config).
//!
//! Every field of a config file section is optional. When the file gives a
//! value, it replaces the config's value; when the file leaves a field out,
//! the config keeps its default.

use crate::config::FlowchartLayoutEngine;
use crate::config::file::{EngineName, NumberOrString};

/// Sets `field` to the file's `value` when the file gives one, and otherwise
/// keeps the current value. A value that cannot be used (a font size of
/// `"large"`, say) also keeps the current value.
pub(super) fn set_if_given<T, V: FileValue<T>>(field: &mut T, value: Option<V>) {
    if let Some(value) = value.and_then(FileValue::into_config_value) {
        *field = value;
    }
}

/// Calls [`set_if_given`] for each listed field. A field has the same name
/// in the config section and in the file section unless it is written
/// `config_name = file_name`, so
///
/// ```ignore
/// set_each_if_given!(theme from file:
///     font_size,
///     cluster_background = cluster_bkg,
/// );
/// ```
///
/// is exactly
///
/// ```ignore
/// set_if_given(&mut theme.font_size, file.font_size.take());
/// set_if_given(&mut theme.cluster_background, file.cluster_bkg.take());
/// ```
macro_rules! set_each_if_given {
    ($config:ident from $file:ident: $($field:ident $(= $file_field:ident)?),+ $(,)?) => {
        $( set_each_if_given!(@one $config, $file, $field $(= $file_field)?); )+
    };
    (@one $config:ident, $file:ident, $field:ident) => {
        set_each_if_given!(@one $config, $file, $field = $field)
    };
    (@one $config:ident, $file:ident, $field:ident = $file_field:ident) => {
        $crate::config::load::given::set_if_given(&mut $config.$field, $file.$file_field.take())
    };
}

/// How a value read from the config file becomes the config's value.
pub(super) trait FileValue<T> {
    /// The config value, or `None` when the file's value cannot be used.
    fn into_config_value(self) -> Option<T>;
}

/// Most values are used as the file gives them.
impl<T> FileValue<T> for T {
    fn into_config_value(self) -> Option<T> {
        Some(self)
    }
}

/// A setting the config keeps as an `Option` (no value means "not set").
impl<T> FileValue<Option<T>> for T {
    fn into_config_value(self) -> Option<Option<T>> {
        Some(Some(self))
    }
}

/// A size written as `14` or `"14"`; other text is not a size.
impl FileValue<f32> for NumberOrString {
    fn into_config_value(self) -> Option<f32> {
        self.as_f32()
    }
}

/// A count written as `3` or `"3"`; `2.5`, `-1` and other text are not counts.
impl FileValue<usize> for NumberOrString<usize> {
    fn into_config_value(self) -> Option<usize> {
        self.as_number()
    }
}

/// A layout engine named in any letter case.
impl FileValue<FlowchartLayoutEngine> for EngineName {
    fn into_config_value(self) -> Option<FlowchartLayoutEngine> {
        Some(self.0)
    }
}

/// A font weight written as `700` or `"bold"`.
impl FileValue<String> for NumberOrString {
    fn into_config_value(self) -> Option<String> {
        Some(self.as_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_given_value_replaces_the_field_and_a_missing_one_keeps_it() {
        let mut size = 12.0_f32;
        set_if_given(&mut size, None::<f32>);
        assert_eq!(size, 12.0);
        set_if_given(&mut size, Some(14.0_f32));
        assert_eq!(size, 14.0);
    }

    #[test]
    fn sizes_and_weights_may_be_written_as_numbers_or_text() {
        let mut size = 12.0_f32;
        set_if_given(&mut size, Some(NumberOrString::String(" 16 ".into())));
        assert_eq!(size, 16.0);
        set_if_given(&mut size, Some(NumberOrString::String("large".into())));
        assert_eq!(size, 16.0, "text that is not a number keeps the size");
        let mut weight = String::from("normal");
        set_if_given(&mut weight, Some(NumberOrString::Number(700.0)));
        assert_eq!(weight, "700");
    }

    #[test]
    fn an_optional_setting_takes_the_given_value() {
        let mut fill: Option<String> = None;
        set_if_given(&mut fill, Some("#fff".to_string()));
        assert_eq!(fill.as_deref(), Some("#fff"));
        set_if_given(&mut fill, None::<String>);
        assert_eq!(fill.as_deref(), Some("#fff"));
    }
}
