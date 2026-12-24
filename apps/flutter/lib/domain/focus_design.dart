import 'dart:convert';

import 'page_theme.dart';

enum FocusPreset {
  pure((PageTheme.perch, false)),
  night((PageTheme.perch, false)),
  graphite((PageTheme.mist, false)),
  paper((PageTheme.perch, true)),
  sepia((PageTheme.parchment, true)),
  midnight((PageTheme.harbor, false));

  const FocusPreset(this.nearest);
  final (PageTheme, bool) nearest;
}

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
  FocusDesign guidesOnly() => FocusDesign(
    FocusPreset.pure,
    dials: {
      for (final MapEntry(:key, :value) in _dials.entries)
        if (key != FocusDial.weight && key != FocusDial.tracking) key: value,
    },
    marks: {
      for (final mark in FocusMark.values)
        if (enabled(mark) != const FocusDesign(FocusPreset.pure).enabled(mark))
          mark: enabled(mark),
    },
    colors: {FocusInk.accent: ?_colors[FocusInk.accent]},
  );
  FocusDesign dressed(FocusDress dress) => _copy(
    family: family ?? dress.family,
    dials: {
      ..._dials,
      if (dress.bold) FocusDial.weight: FocusDial.weight.max,
      if (dress.bold) FocusDial.accentWeight: FocusDial.accentWeight.max,
      if (dress.letters != 0)
        FocusDial.tracking: (dress.letters * 100).round().clamp(
          FocusDial.tracking.min,
          FocusDial.tracking.max,
        ),
    },
    colors: {
      FocusInk.background: dress.paper,
      FocusInk.text: dress.ink,
      FocusInk.accent: _colors[FocusInk.accent] ?? dress.accent,
    },
  );
  bool get guided => enabled(FocusMark.top) || enabled(FocusMark.bottom);
  FocusDesign guide({required bool on}) =>
      toggle(FocusMark.top, on).toggle(FocusMark.bottom, on);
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

typedef FocusDress = ({
  int paper,
  int ink,
  int accent,
  String family,
  bool bold,
  double letters,
});

class FocusCollection {
  FocusCollection()
    : _items = [for (final p in FocusPreset.values) FocusDesign(p)];
  final List<FocusDesign> _items;
  List<FocusDesign> get items => List.unmodifiable(_items);
  int _selected = 0;
  int get selected => _selected;
  bool _own = false;
  bool get own => _own;
  FocusDesign _shared = const FocusDesign(FocusPreset.pure);
  FocusDesign get current => _own ? _items[_selected] : _shared;
  int _brightness = 100;
  bool _everywhere = true;
  int get brightness => _brightness;
  int get pageBrightness => _everywhere ? _brightness : 100;
  set brightness(int n) {
    _brightness = n.clamp(12, 100);
    _everywhere = true;
  }

  Iterable<FocusDesign> get copies => _items.where((d) => d.name != null);

  void select(int index) {
    _selected = RangeError.checkValidIndex(index, _items);
    _own = true;
  }

  void update(FocusDesign design) =>
      _own ? _items[_selected] = design : _shared = design;

  void followTheme() {
    if (!_own) return;
    _shared = current.guidesOnly();
    _own = false;
  }

  FocusDesign dressed(FocusDress dress) =>
      _own ? current : current.dressed(dress);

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
    'own': _own,
    'shared': _shared,
    'everywhere': _everywhere,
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
      collection._everywhere =
          data['everywhere'] != false &&
          (data.containsKey('everywhere') || collection.brightness == 100);
      if (FocusDesign.parse(data['shared']) case final shared?) {
        collection._shared = shared;
      }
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
      final chosen = collection._items[collection._selected];
      collection._own = switch (data['own']) {
        final bool own => own,
        _ => chosen.preset != FocusPreset.pure || chosen.adjusted,
      };
    } on FormatException {
      return FocusCollection();
    }
    return collection;
  }
}
