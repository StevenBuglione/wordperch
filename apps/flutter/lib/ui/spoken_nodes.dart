import 'dart:typed_data';
import 'dart:ui';

final class SpokenNodes implements SemanticsUpdateBuilder {
  SpokenNodes(this._told, {this.browserButtons});
  final SemanticsUpdateBuilder _told;
  final Set<int>? browserButtons;

  static const usual = 2;

  static int level(SemanticsFlags flags, int given) =>
      given == 0 && flags.isHeader ? usual : given;

  static const _nobody = -1;

  int _owner(int id, SemanticsFlags flags, int given) {
    final buttons = browserButtons;
    if (buttons == null) return given;
    flags.isButton ? buttons.add(id) : buttons.remove(id);
    return buttons.contains(given) ? _nobody : given;
  }

  @override
  SemanticsUpdate build() => _told.build();

  @override
  void updateCustomAction({
    required int id,
    String? label,
    String? hint,
    int overrideId = -1,
  }) => _told.updateCustomAction(
    id: id,
    label: label,
    hint: hint,
    overrideId: overrideId,
  );

  @override
  void updateNode({
    required int id,
    required SemanticsFlags flags,
    required int actions,
    required int maxValueLength,
    required int currentValueLength,
    required int textSelectionBase,
    required int textSelectionExtent,
    required int platformViewId,
    required int scrollChildren,
    required int scrollIndex,
    required int traversalParent,
    required double scrollPosition,
    required double scrollExtentMax,
    required double scrollExtentMin,
    required Rect rect,
    required String identifier,
    required String label,
    required List<StringAttribute> labelAttributes,
    required String value,
    required List<StringAttribute> valueAttributes,
    required String increasedValue,
    required List<StringAttribute> increasedValueAttributes,
    required String decreasedValue,
    required List<StringAttribute> decreasedValueAttributes,
    required String hint,
    required List<StringAttribute> hintAttributes,
    required String tooltip,
    TextDirection? textDirection,
    required Float64List transform,
    required Float64List hitTestTransform,
    required Int32List childrenInTraversalOrder,
    required Int32List childrenInHitTestOrder,
    required Int32List additionalActions,
    int headingLevel = 0,
    String? linkUrl,
    SemanticsRole role = SemanticsRole.none,
    required List<String>? controlsNodes,
    SemanticsValidationResult validationResult = SemanticsValidationResult.none,
    SemanticsHitTestBehavior hitTestBehavior = SemanticsHitTestBehavior.defer,
    required SemanticsInputType inputType,
    required Locale? locale,
    required String minValue,
    required String maxValue,
  }) => _told.updateNode(
    id: id,
    flags: flags,
    actions: actions,
    maxValueLength: maxValueLength,
    currentValueLength: currentValueLength,
    textSelectionBase: textSelectionBase,
    textSelectionExtent: textSelectionExtent,
    platformViewId: platformViewId,
    scrollChildren: scrollChildren,
    scrollIndex: scrollIndex,
    traversalParent: _owner(id, flags, traversalParent),
    scrollPosition: scrollPosition,
    scrollExtentMax: scrollExtentMax,
    scrollExtentMin: scrollExtentMin,
    rect: rect,
    identifier: identifier,
    label: label,
    labelAttributes: labelAttributes,
    value: value,
    valueAttributes: valueAttributes,
    increasedValue: increasedValue,
    increasedValueAttributes: increasedValueAttributes,
    decreasedValue: decreasedValue,
    decreasedValueAttributes: decreasedValueAttributes,
    hint: hint,
    hintAttributes: hintAttributes,
    tooltip: tooltip,
    textDirection: textDirection,
    transform: transform,
    hitTestTransform: hitTestTransform,
    childrenInTraversalOrder: childrenInTraversalOrder,
    childrenInHitTestOrder: childrenInHitTestOrder,
    additionalActions: additionalActions,
    headingLevel: browserButtons == null
        ? level(flags, headingLevel)
        : headingLevel,
    linkUrl: linkUrl ?? '',
    role: role,
    controlsNodes: controlsNodes,
    validationResult: validationResult,
    hitTestBehavior: hitTestBehavior,
    inputType: inputType,
    locale: locale,
    minValue: minValue,
    maxValue: maxValue,
  );
}
