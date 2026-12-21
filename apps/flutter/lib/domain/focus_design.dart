import 'dart:convert';

enum FocusPreset { pure, night, graphite, paper, sepia, midnight }

enum FocusInk { background, text, accent, guide, progress }

enum FocusDial {
  size(65, 160, 100),
  weight(3, 7, 5),
  tracking(-3, 12, 0),
  position(-100, 100, 0),
  anchor(28, 60, 38),
  landscapeAnchor(32, 64, 46),
  accentWeight(3, 7, 6),
  width(20, 100, 72),
  thickness(1, 4, 1),
  opacity(10, 100, 48),
  gap(0, 30, 10);

  const FocusDial(this.min, this.max, this.initial);
  final int min, max, initial;
}

enum FocusMark { fixed, highlight, top, bottom }

class FocusDesign {
  const FocusDesign(
    this.preset, {
    this.family,
    this.name,
    Map<FocusDial, int> dials = const {},
    Map<FocusInk, int> colors = const {},
    Map<FocusMark, bool> marks = const {},
  }) : _dials = dials,
       _colors = colors,
       _marks = marks;
  final FocusPreset preset;
  final String? family, name;
  final Map<FocusDial, int> _dials;
  final Map<FocusInk, int> _colors;
  final Map<FocusMark, bool> _marks;

  int value(FocusDial dial) => _dials[dial] ?? dial.initial;
  int? ink(FocusInk slot) => _colors[slot];
  bool enabled(FocusMark mark) =>
      _marks[mark] ??
      switch (mark) {
        FocusMark.fixed => true,
        FocusMark.highlight => preset != FocusPreset.pure,
        _ => false,
      };
  bool get adjusted =>
      family != null ||
      _marks.isNotEmpty ||
      _dials.isNotEmpty ||
      _colors.isNotEmpty;
  FocusDesign _copy({
    String? name,
    String? family,
    Map<FocusDial, int>? dials,
    Map<FocusInk, int>? colors,
    Map<FocusMark, bool>? marks,
  }) => FocusDesign(
    preset,
    name: name ?? this.name,
    family: family ?? this.family,
    dials: dials ?? _dials,
    colors: colors ?? _colors,
    marks: marks ?? _marks,
  );

  FocusDesign named(String label) => _copy(name: label.trim());
  FocusDesign withFont(String font) => _copy(family: font);
  FocusDesign reset() => FocusDesign(preset, name: name);
  FocusDesign set(FocusDial dial, int value) =>
      _copy(dials: {..._dials, dial: value.clamp(dial.min, dial.max)});
  FocusDesign toggle(FocusMark mark, bool value) =>
      _copy(marks: {..._marks, mark: value});
  FocusDesign tint(FocusInk slot, int? value) {
    final colors = {..._colors};
    if (value == null) {
      colors.remove(slot);
    } else {
      colors[slot] = value & 0xffffff;
    }
    return _copy(colors: colors);
  }

  Map<String, Object> toJson() => {
    'preset': preset.name,
    'name': ?name,
    'family': ?family,
    for (final e in _dials.entries) e.key.name: e.value,
    for (final e in _marks.entries) e.key.name: e.value,
    for (final e in _colors.entries) e.key.name: e.value,
  };

  static FocusDesign? parse(Object? raw) {
    if (raw is! Map<String, Object?>) return null;
    final preset = FocusPreset.values
        .where((v) => v.name == raw['preset'])
        .firstOrNull;
    if (preset == null) return null;
    var style = FocusDesign(preset);
    if (raw['name'] case final String name
        when name.trim().isNotEmpty && name.length <= 128) {
      style = style.named(name);
    }
    if (raw['family'] case final String font
        when font == 'inter' || font == 'serif' || font.startsWith('font:')) {
      style = style.withFont(font);
    }
    for (final dial in FocusDial.values) {
      if (raw[dial.name] case final int n) style = style.set(dial, n);
    }
    for (final mark in FocusMark.values) {
      if (raw[mark.name] case final bool flag) style = style.toggle(mark, flag);
    }
    for (final slot in FocusInk.values) {
      if (raw[slot.name] case final int n when n >= 0 && n <= 0xffffff) {
        style = style.tint(slot, n);
      }
    }
    return style;
  }
}

class FocusCollection {
  FocusCollection()
    : _items = [for (final p in FocusPreset.values) FocusDesign(p)];
  final List<FocusDesign> _items;
  List<FocusDesign> get items => List.unmodifiable(_items);
  int _selected = 0;
  int get selected => _selected;
  FocusDesign get current => _items[_selected];
  int _brightness = 100;
  int get brightness => _brightness;
  set brightness(int n) => _brightness = n.clamp(12, 100);
  void select(int index) =>
      _selected = RangeError.checkValidIndex(index, _items);
  void update(FocusDesign design) => _items[_selected] = design;
  bool canName(String value) =>
      value.trim().isNotEmpty &&
      value.trim().length <= 128 &&
      !_items.any((t) => t.name?.toLowerCase() == value.trim().toLowerCase());
  void duplicate(String name) {
    if (!canName(name)) throw ArgumentError.value(name);
    _items.insert(FocusPreset.values.length, current.named(name));
    _selected = FocusPreset.values.length;
  }

  void removeCopy() {
    if (current.name == null) return;
    final preset = current.preset;
    _items.removeAt(_selected);
    _selected = preset.index;
  }

  String encode() => jsonEncode({
    'v': 1,
    'themes': _items,
    'active': selected,
    'brightness': brightness,
  });
  static FocusCollection read(String? raw) {
    final collection = FocusCollection();
    if (raw == null) return collection;
    try {
      final data = jsonDecode(raw) as Object?;
      if (data is! Map<String, Object?> || data['v'] != 1) return collection;
      if (data['brightness'] case final int n) collection.brightness = n;
      if (data['themes'] case final List<Object?> themes) {
        for (final (i, item) in themes.indexed) {
          final design = FocusDesign.parse(item);
          if (design == null) continue;
          if (design.name == null) {
            collection._items[design.preset.index] = design;
          } else if (collection.canName(design.name!)) {
            collection._items.add(design);
          } else {
            continue;
          }
          if (i == data['active']) {
            collection._selected = collection._items.indexOf(design);
          }
        }
      }
    } on FormatException {
      return FocusCollection();
    }
    return collection;
  }
}
