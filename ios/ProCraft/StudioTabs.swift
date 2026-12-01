import SwiftUI

/// How a slider reads. `size` reads the size the control sets as a percent (Max at its end), `both`
/// goes both ways from 0% in its middle, -100% to Max (and `follow` and `grade` to a name of their
/// own), `double` reads 100% at its middle; `metal` and `gloss` name their ends as a material's
/// metalness and roughness.
enum Shown {
    case percent, both, count, tip, movement, zoom, charge, size, follow, grade, double, twice, metal, gloss
}

/// What a control waits on: another control's key and the choice it must be on; greyed out
/// otherwise.
struct EnabledBy {
    let key: String
    let choice: Int
}

/// A choice among kinds shown as an icon and a name.
struct StudioKind {
    let icon: PcIcon
    let name: String
}

/// One control in the brush studio.
indirect enum StudioControl {
    case slider(key: String, label: String, shown: Shown, enabledBy: EnabledBy?)
    case toggle(key: String, label: String, enabledBy: EnabledBy?)
    case choice(key: String, options: [String])
    case kinds(key: String, options: [StudioKind])
    /// The taper's two ends on a bar, with the switch linking their sizes under it.
    case taperBar(start: String, end: String, link: String)
    case pressureCurve
    /// The tilt angle on its quarter-circle graph.
    case tiltAngle
    /// The shape's roundness and angle on an ellipse with handles.
    case roundness
    /// The brush's kind of source image, opening its editor.
    case source(label: String, kind: SourceKind)
    /// A blend mode, kept by the engine's number for it, picked from a list.
    case picker(key: String, label: String)
    /// A card that a tap on its title opens to show its controls inside it.
    case disclosure(label: String, controls: [StudioControl])
    case previewCard
    case about
}

struct StudioSection {
    let title: String?
    let controls: [StudioControl]
}

/// A page of the studio: its name, its icon (shown `iconSize` across) and its sections.
struct StudioTab {
    let name: String
    let icon: PcIcon
    let iconSize: CGFloat
    let sections: [StudioSection]
}

private func slider(_ key: String, _ label: String, _ shown: Shown = .percent, enabledBy: EnabledBy? = nil) -> StudioControl {
    .slider(key: key, label: label, shown: shown, enabledBy: enabledBy)
}

private func toggle(_ key: String, _ label: String, enabledBy: EnabledBy? = nil) -> StudioControl {
    .toggle(key: key, label: label, enabledBy: enabledBy)
}

private func section(_ title: String?, _ controls: [StudioControl]) -> StudioSection {
    StudioSection(title: title, controls: controls)
}

private let filtering: [String] = [tr("No filtering"), tr("Classic filtering"), tr("Improved filtering")]

/// A colour's hue, saturation and brightness sliders, then its secondary colour's.
private func colorJitter(_ prefix: String, both: Bool, secondary: String) -> [StudioControl] {
    let shown: Shown = both ? .both : .percent
    return [
        slider("\(prefix)_hue", tr("Hue"), shown),
        slider("\(prefix)_saturation", tr("Saturation"), shown),
        slider("\(prefix)_brightness", tr("Brightness"), shown),
        slider(secondary, tr("Secondary Color")),
    ]
}

/// The studio's tabs, in order, with what each shows.
let studioTabs: [StudioTab] = [
    strokePathTab, stabilizationTab, taperTab, shapeTab, grainTab, renderingTab, wetMixTab, colorDynamicsTab,
    dynamicsTab, stylusTab, propertiesTab, materialsTab, previewTab, aboutTab,
]

private let strokePathTab = StudioTab(name: message("Stroke path"), icon: PcIcons.studioStroke, iconSize: 33, sections: [
    section(tr("Stroke properties"), [
        slider("spacing", tr("Spacing")), slider("spacing_jitter", tr("Spacing Jitter")), slider("jitter_lateral", tr("Jitter Lateral")),
        slider("jitter_linear", tr("Jitter Linear")), slider("falloff", tr("Fall off")),
    ]),
])

private let stabilizationTab = StudioTab(name: message("Stabilization"), icon: PcIcons.studioStabilize, iconSize: 45, sections: [
    section(tr("StreamLine"), [slider("streamline", tr("Amount")), slider("streamline_pressure", tr("Pressure"))]),
    section(tr("Stabilization"), [slider("stabilization", tr("Amount"))]),
    section(tr("Motion filtering"), [slider("motion_filtering", tr("Amount")), slider("motion_expression", tr("Expression"))]),
])

private let taperTab = StudioTab(name: message("Taper"), icon: PcIcons.studioTaper, iconSize: 41, sections: [
    section(tr("Pressure taper"), [
        .taperBar(start: "pen_taper_start", end: "pen_taper_end", link: "pen_taper_link"),
        slider("pen_taper_size", tr("Size")), slider("pen_taper_opacity", tr("Opacity")), slider("pen_taper_pressure", tr("Pressure")),
        slider("pen_taper_tip", tr("Tip"), .tip), toggle("pen_tip_animation", tr("Tip animation")),
    ]),
    section(tr("Touch taper"), [
        .taperBar(start: "touch_taper_start", end: "touch_taper_end", link: "touch_taper_link"),
        slider("touch_taper_size", tr("Size")), slider("touch_taper_opacity", tr("Opacity")), slider("touch_taper_tip", tr("Tip"), .tip),
    ]),
    section(tr("Taper properties"), [toggle("classic_taper", tr("Classic taper"))]),
])

private let shapeTab = StudioTab(name: message("Shape"), icon: PcIcons.studioShape, iconSize: 45, sections: [
    section(nil, [.source(label: tr("Shape Source"), kind: .shape)]),
    section(tr("Input style"), [
        .choice(key: "input_style", options: [tr("Touch only"), tr("Azimuth"), tr("Azimuth and barrel roll")]),
        // only with the barrel roll to follow
        toggle("relative_to_stroke", tr("Relative to stroke"), enabledBy: EnabledBy(key: "input_style", choice: 2)),
    ]),
    section(tr("Touch properties"), [slider("shape_rotation", tr("Rotation"), .follow)]),
    section(tr("Shape properties"), [
        slider("scatter", tr("Scatter"), .twice), slider("count", tr("Count"), .count), slider("count_jitter", tr("Count jitter")),
        toggle("randomized", tr("Randomized")), toggle("flip_x", tr("Flip X")), toggle("flip_y", tr("Flip Y")),
        .roundness, slider("pressure_roundness", tr("Pressure Roundness"), .both),
        slider("tilt_roundness", tr("Tilt roundness"), .both), slider("roundness_jitter_y", tr("Roundness Vertical Jitter")),
        slider("roundness_jitter_x", tr("Roundness Horizontal Jitter")),
    ]),
    section(tr("Shape filtering"), [.choice(key: "shape_filtering", options: filtering)]),
])

private let grainTab = StudioTab(name: message("Grain"), icon: PcIcons.studioGrain, iconSize: 45, sections: [
    section(nil, [.source(label: tr("Grain Source"), kind: .grain)]),
    section(tr("Grain behavior"), [
        .kinds(key: "grain_behavior", options: [
            StudioKind(icon: PcIcons.grainMoving, name: tr("Moving")), StudioKind(icon: PcIcons.grainTexturized, name: tr("Texturized")),
        ]),
        slider("grain_movement", tr("Movement"), .movement), slider("grain_scale", tr("Scale")), slider("grain_zoom", tr("Zoom"), .zoom),
        slider("grain_rotation", tr("Rotation"), .follow), slider("grain_depth", tr("Depth")), slider("grain_depth_min", tr("Depth minimum")),
        slider("grain_depth_jitter", tr("Depth jitter")), toggle("grain_offset_jitter", tr("Offset jitter")),
        .picker(key: "grain_blend", label: tr("Blend mode")), slider("grain_brightness", tr("Brightness"), .both),
        slider("grain_contrast", tr("Contrast"), .both),
    ]),
    section(tr("Grain filtering"), [.choice(key: "grain_filtering", options: filtering)]),
    section(tr("3D grain behaviour"), [toggle("grain_follows_camera", tr("Grain follows camera"))]),
])

private let renderingTab = StudioTab(name: message("Rendering"), icon: PcIcons.studioRendering, iconSize: 37, sections: [
    section(tr("Rendering mode"), [
        .choice(key: "rendering_mode", options: [tr("Light Glaze"), tr("Uniformed Glaze"), tr("Intense Glaze"), tr("Heavy Glaze"), tr("Uniform Blending"), tr("Intense Blending")]),
    ]),
    section(tr("Blending"), [
        slider("flow", tr("Flow")), slider("wet_edges", tr("Wet edges")), slider("burnt_edges", tr("Burnt edges")),
        .picker(key: "burnt_blend", label: tr("Burnt edges mode")), .picker(key: "blend_mode", label: tr("Blend mode")),
        toggle("luminance_blending", tr("Luminance blending")), toggle("alpha_threshold", tr("Alpha Threshold")),
        slider("alpha_threshold_amount", tr("Threshold Amount"), enabledBy: EnabledBy(key: "alpha_threshold", choice: 1)),
        // only for a brush paired with another, which none are yet
        toggle("classic_combine", tr("Classic Normal Combine mode"), enabledBy: EnabledBy(key: "dual_brush", choice: 1)),
    ]),
])

private let wetMixTab = StudioTab(name: message("Wet Mix"), icon: PcIcons.studioWet, iconSize: 45, sections: [
    section(tr("Wet mix"), [
        slider("wet_dilution", tr("Dilution")), slider("wet_charge", tr("Charge"), .charge), slider("wet_attack", tr("Attack")),
        slider("wet_pull", tr("Pull")), slider("wet_grade", tr("Grade"), .grade), slider("wet_blur", tr("Blur")),
        slider("wet_blur_jitter", tr("Blur jitter")), slider("wet_jitter", tr("Wetness jitter")),
    ]),
])

private let colorDynamicsTab = StudioTab(name: message("Color dynamics"), icon: PcIcons.studioColor, iconSize: 41, sections: [
    section(tr("Stamp color jitter"), [
        slider("stamp_hue", tr("Hue")), slider("stamp_saturation", tr("Saturation")), slider("stamp_lightness", tr("Lightness")),
        slider("stamp_darkness", tr("Darkness")), slider("stamp_secondary", tr("Secondary color")),
    ]),
    section(tr("Stroke color jitter"), [
        slider("stroke_hue", tr("Hue")), slider("stroke_saturation", tr("Saturation")), slider("stroke_lightness", tr("Lightness")),
        slider("stroke_darkness", tr("Darkness")), slider("stroke_secondary", tr("Secondary color")),
    ]),
    section(tr("Color pressure"), colorJitter("pressure", both: true, secondary: "pressure_secondary")),
    section(tr("Color tilt"), colorJitter("tilt", both: true, secondary: "tilt_secondary")),
    section(tr("Color barrel roll"), colorJitter("roll", both: false, secondary: "roll_secondary")),
])

private let dynamicsTab = StudioTab(name: message("Dynamics"), icon: PcIcons.studioDynamics, iconSize: 37, sections: [
    section(tr("Speed"), [slider("speed_size", tr("Size"), .both), slider("speed_opacity", tr("Opacity"), .both), slider("speed_spacing", tr("Spacing"))]),
    section(tr("Jitter"), [slider("jitter_size", tr("Size")), slider("jitter_opacity", tr("Opacity"))]),
])

private let stylusTab = StudioTab(name: message("Apple Pencil"), icon: PcIcons.studioStylus, iconSize: 43, sections: [
    section(tr("Pressure"), [
        .pressureCurve, slider("pressure_size", tr("Size"), .both), slider("pressure_flow", tr("Opacity")),
        slider("pressure_opacity", tr("Flow"), .both), slider("pressure_bleed", tr("Bleed")),
    ]),
    section(tr("Tilt"), [
        .tiltAngle, slider("tilt_opacity", tr("Opacity")), slider("tilt_gradation", tr("Gradation")),
        slider("tilt_bleed", tr("Bleed")), slider("tilt_size", tr("Size")), toggle("tilt_size_compression", tr("Size compression")),
    ]),
    section(tr("Barrel roll"), [slider("roll_size", tr("Size"), .both), slider("roll_opacity", tr("Opacity")), slider("roll_bleed", tr("Bleed"))]),
    section(tr("Cursor outline"), [.choice(key: "cursor_outline", options: [tr("None"), tr("Contrast"), tr("Active color")])]),
    section(tr("Hover"), [slider("hover_pressure", tr("Estimated pressure"))]),
    section(tr("Hover fill"), [.choice(key: "hover_fill", options: [tr("None"), tr("Shape"), tr("All")])]),
])

private let propertiesTab = StudioTab(name: message("Properties"), icon: PcIcons.studioProperties, iconSize: 49, sections: [
    section(tr("Brush properties"), [toggle("orient_to_screen", tr("Orient to screen")), slider("smudge_pull", tr("Smudge Pull"))]),
    section(tr("Brush behavior"), [
        slider("max_size", tr("Maximum size"), .size), slider("min_size", tr("Minimum size"), .size),
        slider("max_opacity", tr("Maximum opacity")), slider("min_opacity", tr("Minimum opacity")),
    ]),
])

private let materialsTab = StudioTab(name: message("Materials"), icon: PcIcons.studioMaterials, iconSize: 29, sections: [
    section(tr("3D Materials"), [
        .disclosure(label: tr("Metallic"), controls: [
            slider("metallic_amount", tr("Amount"), .metal), .source(label: tr("Metallic Source"), kind: .metallic),
            slider("metallic_scale", tr("Scale")),
        ]),
        .disclosure(label: tr("Roughness"), controls: [
            slider("roughness_amount", tr("Amount"), .gloss), .source(label: tr("Roughness Source"), kind: .roughness),
            slider("roughness_scale", tr("Scale")),
        ]),
    ]),
])

private let previewTab = StudioTab(name: message("Preview"), icon: PcIcons.studioPreview, iconSize: 45, sections: [
    section(tr("Preview render"), [.previewCard]),
    section(tr("Preview properties"), [
        toggle("preview_stamp", tr("Use stamp preview")), slider("preview_size", tr("Size")), slider("preview_pressure_min", tr("Pressure Minimum")),
        slider("preview_pressure_scale", tr("Pressure Scale"), .double), toggle("preview_wet_mix", tr("Wet Mix")),
        slider("preview_tilt_offset", tr("Tilt angle"), .both),
    ]),
])

private let aboutTab = StudioTab(name: message("About this brush"), icon: PcIcons.studioAbout, iconSize: 45, sections: [
    section(nil, [.about]),
])

/// Every key the studio's controls read.
let studioKeys: [String] = {
    var keys: [String] = []
    func add(_ key: String) {
        if !key.isEmpty, !keys.contains(key) {
            keys.append(key)
        }
    }
    func read(_ control: StudioControl) {
        switch control {
        case let .slider(key, _, _, _):
            // a slider's own tilt switch and angle, which its keypad shows
            let extras = sliderExtras(key: key)
            add(key)
            add(extras.tiltSwitch)
            add(extras.tiltAngle)
        case let .toggle(key, _, _):
            add(key)
        case let .choice(key, _):
            add(key)
        case let .kinds(key, _):
            add(key)
        case let .picker(key, _):
            add(key)
        case let .taperBar(start, end, link):
            add(start)
            add(end)
            add(link)
        case .tiltAngle:
            add("tilt_angle")
        case .roundness:
            add("roundness")
            add("shape_angle")
        case let .disclosure(_, controls):
            controls.forEach(read)
        case .pressureCurve, .source, .previewCard, .about:
            break
        }
    }
    for tab in studioTabs {
        for section in tab.sections {
            section.controls.forEach(read)
        }
    }
    add("most_size")
    return keys
}()
