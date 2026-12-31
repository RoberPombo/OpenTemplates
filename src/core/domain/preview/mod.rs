//! Dominio del preview, portado de `OpenConfApp/src/domain/preview`.

pub mod element;

pub use element::{
    PREVIEW_ELEMENT_LIMITS, PREVIEW_ELEMENT_SOURCE, PREVIEW_ELEMENT_VERSION,
    PREVIEW_STYLE_PROPS, PreviewElementContext, PreviewElementLimits, PreviewRect,
    PreviewSelectorMessage, PreviewSelectorMessageType, clip_element,
    is_preview_selector_message, sanitize_preview_element, strip_preview_proxy_path,
};
