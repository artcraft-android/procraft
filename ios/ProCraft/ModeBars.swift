import SwiftUI

private var modeBar: Color { Look.shared.light ? Color(argb: 0xD6EE_EEEE) : Color(argb: 0xD63B_3B3B) }
private var modeText: Color { Look.shared.light ? Color(argb: 0xFF6A_6A6A) : Color(argb: 0xFFC5_C5C5) }
private var modesFill: Color { Look.shared.light ? Color(argb: 0xFFFF_FFFF) : Color(argb: 0xFF7B_7B7B) }

private extension QuickShapeKind {
    var label: String {
        switch self {
        case .line: "Line"
        case .polyline: "Polyline"
        case .arc: "Arc"
        case .ellipse: "Ellipse"
        case .circle: "Circle"
        case .triangle: "Triangle"
        case .equilateralTriangle: "Equilateral"
        case .quadrilateral: "Quadrilateral"
        case .rectangle: "Rectangle"
        case .square: "Square"
        case .curve: "Curve"
        }
    }

    var icon: PcIcon {
        switch self {
        case .line: PcIcons.shapeLine
        case .polyline: PcIcons.shapePolyline
        case .arc: PcIcons.shapeArc
        case .ellipse: PcIcons.shapeEllipse
        case .circle: PcIcons.shapeCircle
        case .triangle: PcIcons.shapeTriangle
        case .equilateralTriangle: PcIcons.shapeEquilateral
        case .quadrilateral: PcIcons.shapeQuad
        case .rectangle: PcIcons.shapeRect
        case .square: PcIcons.shapeSquare
        // a plugin's curve
        case .curve: PcIcons.shapeArc
        }
    }
}

/// The bar a snapped stroke shows: the shape's name (and, while its handles show, "Editing" and
/// the kind in grey); a tap shows the handles, and the kinds it can be shown as below.
struct QuickShapeBar: View {
    let model: CanvasModel

    var body: some View {
        if let info = model.quickShape {
            let choosing = model.quickShapeEditing && info.choices.count > 1
            VStack(spacing: 0) {
                HStack(spacing: 0) {
                    // drawn in a 28 frame, shown as it is
                    PcIconView(info.kind.icon, size: 28, color: modeText)
                        .frame(width: 29, height: 28)
                    Text(verbatim: model.quickShapeEditing ? "Editing" : info.kind.label)
                        .font(.system(size: 17, weight: .bold))
                        .foregroundStyle(modeText)
                        .lineLimit(1)
                    if choosing {
                        Text(verbatim: info.kind.label)
                            .font(.system(size: 15))
                            .foregroundStyle(Color(argb: 0xFF9A_9A9A))
                            .lineLimit(1)
                            .padding(.leading, 3)
                    }
                    if info.choices.count > 1 {
                        PcIconView(PcIcons.disclose, size: 32, color: modeText)
                            .frame(width: 33, height: 32)
                    }
                }
                .frame(maxWidth: .infinity, minHeight: 32, maxHeight: 32)
                .background(modeBar)
                .contentShape(Rectangle())
                .onTapGesture { model.quickShapeEditing = true }
                if choosing {
                    let each: CGFloat = info.choices.count > 2 ? 154 : 116
                    QuickShapeChoices(model: model, info: info, each: each, height: 32)
                        .padding(.top, 20)
                }
            }
        }
    }
}

private struct QuickShapeChoices: View {
    let model: CanvasModel
    let info: QuickShapeInfo
    let each: CGFloat
    let height: CGFloat
    var animate = false

    var body: some View {
        let selected = info.choices.firstIndex(of: info.kind)
        HStack(spacing: 2) {
            ForEach(info.choices, id: \.self) { kind in
                let chosen = kind == info.kind
                let ink: Color = chosen || !Look.shared.light ? .white : modeText
                Button {
                    model.chooseQuickShape(kind)
                } label: {
                    HStack(spacing: 6) {
                        if each >= 116 {
                            PcIconView(kind.icon, size: 28, color: ink)
                        }
                        Text(verbatim: kind.label)
                            .font(.system(size: 14))
                            .foregroundStyle(ink)
                            .lineLimit(1)
                    }
                    .frame(width: each, height: height - 4)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(2)
        .background(alignment: .leading) {
            if let selected {
                Capsule().fill(Pc.accent)
                    .frame(width: each, height: height - 4)
                    .offset(x: 2 + (each + 2) * CGFloat(selected))
                    .animation(animate ? .easeInOut(duration: 0.25) : nil, value: selected)
                    .allowsHitTesting(false)
            }
        }
        .background(Capsule().fill(modesFill))
    }
}

private struct ShapePickerKey: Equatable {
    let kind: QuickShapeKind
    let anchor: QuickShapeControlAnchor
}

struct QuickShapeControls: View {
    let model: CanvasModel
    let screen: CGSize
    let obstacles: [CGRect]

    var body: some View {
        if let info = model.quickShape {
            let plugins = PluginsModel.shared
            let _ = plugins.changes
            let rightDrawing = !AppSettings.shared.rightHanded
            if let corner = plugins.store.quickshapeEditCorner(rightHanded: rightDrawing) {
                if model.picking == nil, !model.quickShapeEditing || info.choices.count > 1 {
                    helper(info, corner, rightDrawing: rightDrawing)
                }
            } else if !model.barsHidden {
                QuickShapeBar(model: model).offset(y: Pc.barShown)
            }
        }
    }

    @ViewBuilder private func helper(_ info: QuickShapeInfo, _ corner: QuickShapeCorner, rightDrawing: Bool) -> some View {
        let side: CGFloat = 44
        let count = CGFloat(max(info.choices.count, 1))
        let each = max(48, min(120, (screen.width - 18) / count - 2))
        let width = model.quickShapeEditing ? (each + 2) * count + 2 : side
        let _ = model.layoutChanges
        let floating = model.barsHidden ? [] : model.panelLayout.order().compactMap { piece -> LayoutRect? in
            guard let r = model.shownPiece(piece) else { return nil }
            return LayoutRect(x: r.x, y: r.y, width: r.width, height: r.height)
        }
        let avoid = obstacles.map { LayoutRect(x: Float($0.minX), y: Float($0.minY), width: Float($0.width), height: Float($0.height)) }
        if let place = quickshapeControlPlacement(
            bounds: info.bounds, pixelsPerPoint: Float(model.pixels),
            window: LayoutRect(x: 0, y: 0, width: Float(screen.width), height: Float(screen.height)),
            avoid: avoid + floating, corner: corner, rightAligned: model.quickShapeEditing ? rightDrawing : nil,
            width: Float(width), height: Float(side)
        ) {
            Group {
                if model.quickShapeEditing {
                    QuickShapeChoices(model: model, info: info, each: each, height: side, animate: true)
                } else {
                    Button {
                        model.quickShapeEditing = true
                    } label: {
                        PcIconView(PcIcons.modePencil, size: 36, color: modeText)
                            .offset(x: 5)
                            .frame(width: side, height: side)
                            .background(Circle().fill(modeBar))
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Edit shape")
                }
            }
            .offset(x: CGFloat(place.rect.x), y: CGFloat(place.rect.y))
            .animation(.easeInOut(duration: 0.25), value: ShapePickerKey(kind: info.kind, anchor: place.anchor))
        } else if !model.barsHidden {
            QuickShapeBar(model: model).offset(y: Pc.barShown)
        }
    }
}

struct QuickShapeObstacles: PreferenceKey {
    static let space = "quick shape canvas"
    static let defaultValue: [CGRect] = []

    static func reduce(value: inout [CGRect], nextValue: () -> [CGRect]) {
        value.append(contentsOf: nextValue())
    }
}

extension View {
    func quickShapeObstacle(_ shown: Bool = true) -> some View {
        background {
            if shown {
                GeometryReader { box in
                    Color.clear.preference(key: QuickShapeObstacles.self, value: [box.frame(in: .named(QuickShapeObstacles.space))])
                }
                .allowsHitTesting(false)
            }
        }
    }
}

/// The snapped shape's handles, while they show: blue dots ringed in white.
struct QuickShapeHandles: View {
    let model: CanvasModel

    var body: some View {
        if let info = model.quickShape, model.quickShapeEditing {
            let pixels = model.pixels
            Canvas { context, _ in
                let h = info.handles
                let points = (0 ..< h.count / 2).map { CGPoint(x: CGFloat(h[$0 * 2]) / pixels, y: CGFloat(h[$0 * 2 + 1]) / pixels) }
                // a curve's (a plugin's): each control on a line to its anchor, each anchor as it
                // sits (round smooth, a triangle free, a square a corner, whose controls aren't shown)
                let curve = info.kind == .curve
                if curve {
                    for i in points.indices {
                        if let anchor = curveOwner(i), !curveFolded(i, info), points.indices.contains(anchor) {
                            var line = Path()
                            line.move(to: points[anchor])
                            line.addLine(to: points[i])
                            context.stroke(line, with: .color(curveControl), lineWidth: 1.5)
                        }
                    }
                }
                for (i, at) in points.enumerated() where !(curve && curveFolded(i, info)) {
                    let ink = curve && i % 3 != 0 ? curveControl : Pc.accent
                    let anchor = curve && i % 3 == 0 && info.anchors.indices.contains(i / 3) ? info.anchors[i / 3] : nil
                    handle(context, at: at, ink: ink, anchor: anchor)
                }
            }
            .allowsHitTesting(false)
        }
    }

    /// A handle at `at` in `ink`: a dot ringed in white, or a curve's anchor as it sits.
    private func handle(_ context: GraphicsContext, at: CGPoint, ink: Color, anchor: QuickShapeAnchor?) {
        switch anchor {
        case .some(.broken):
            let r: CGFloat = 7.5
            var tri = Path()
            tri.move(to: CGPoint(x: at.x, y: at.y - r))
            tri.addLine(to: CGPoint(x: at.x - r * 0.87, y: at.y + r * 0.5))
            tri.addLine(to: CGPoint(x: at.x + r * 0.87, y: at.y + r * 0.5))
            tri.closeSubpath()
            context.fill(tri, with: .color(ink))
            context.stroke(tri, with: .color(.white), lineWidth: 1.5)
        case .some(.corner):
            context.fill(Path(CGRect(x: at.x - 6.5, y: at.y - 6.5, width: 13, height: 13)), with: .color(.white))
            context.fill(Path(CGRect(x: at.x - 5, y: at.y - 5, width: 10, height: 10)), with: .color(ink))
        case .some(.smooth), .none:
            context.fill(Path(ellipseIn: CGRect(x: at.x - 6.5, y: at.y - 6.5, width: 13, height: 13)), with: .color(.white))
            context.fill(Path(ellipseIn: CGRect(x: at.x - 5, y: at.y - 5, width: 10, height: 10)), with: .color(ink))
        }
    }
}

/// A curve's controls' green.
private let curveControl = Color(argb: 0xFF60_E078)

/// The anchor a curve's handle `i` belongs to, if it is a control (anchors are every third).
private func curveOwner(_ i: Int) -> Int? {
    switch i % 3 {
    case 1:
        return i - 1
    case 2:
        return i + 1
    default:
        return nil
    }
}

/// Whether a curve's handle `i` is a control of a corner, worked out and so not shown.
private func curveFolded(_ i: Int, _ info: QuickShapeInfo) -> Bool {
    guard let anchor = curveOwner(i), info.anchors.indices.contains(anchor / 3) else { return false }
    return info.anchors[anchor / 3] == .corner
}

/// With the interface hidden, the button in the top left that brings it back.
struct ShowInterfaceButton: View {
    let model: CanvasModel

    var body: some View {
        // its glyph is drawn wider than it is tall: 50 units shown 36.7 by 32
        PcIconView(PcIcons.fullScreen, size: 36.7, color: Pc.sideGlyph)
            .frame(width: 44, height: 44)
            .contentShape(Rectangle())
            .onTapGesture { model.toggleBars() }
            .offset(x: 20)
    }
}

/// Layer Select's list: the layers drawn under the point, top first, the current one blue. A tap
/// beside it closes it.
struct LayerChoiceList: View {
    let model: CanvasModel
    let choice: LayerChoiceAt
    let screen: CGSize

    var body: some View {
        let height = CGFloat(choice.ids.count * 44 + 16)
        let x = min(max(choice.at.x, 8), screen.width - 208)
        let y = min(max(choice.at.y + 24, 8), screen.height - height)
        let shape = RoundedRectangle(cornerRadius: 16, style: .circular)
        ZStack(alignment: .topLeading) {
            Color.clear
                .contentShape(Rectangle())
                .onTapGesture { model.layerChoice = nil }
            VStack(spacing: 0) {
                ForEach(choice.ids, id: \.self) { id in
                    if let l = model.layers.first(where: { $0.id == id }) {
                        Text(verbatim: l.name)
                            .font(.system(size: 16))
                            .foregroundStyle(l.current ? Color.white : Pc.panelTitle)
                            .lineLimit(1)
                            .padding(.leading, 16)
                            .frame(maxWidth: .infinity, minHeight: 44, maxHeight: 44, alignment: .leading)
                            .background(l.current ? Pc.accent : Color.clear)
                            .contentShape(Rectangle())
                            .onTapGesture {
                                model.selectLayer(id)
                                model.layerChoice = nil
                            }
                    }
                }
            }
            .padding(.vertical, 8)
            .frame(width: 200, height: height)
            .background(shape.fill(Pc.popoverFill))
            .clipShape(shape)
            .offset(x: x, y: y)
        }
    }
}
