import 'package:flutter/widgets.dart';

import '../../data/reading_settings.dart';
import '../../domain/focus_design.dart';
import '../../domain/page_theme.dart';
import '../../ui/haptics.dart';
import '../display_options.dart';
import '../focus/profile.dart';
import '../reading_session.dart';

enum GuideColor {
  none(null),
  theme(null),
  coral(0xff8677),
  amber(0xf4be6c),
  mint(0x65d8b1),
  azure(0x6eb8ff),
  lilac(0xc5a1fe);

  const GuideColor(this.value);
  final int? value;

  static GuideColor? of(FocusDesign design) {
    if (!design.enabled(FocusMark.highlight)) return none;
    final own = design.ink(FocusInk.accent);
    return own == null
        ? theme
        : values.where((color) => color.value == own).firstOrNull;
  }
}

class ThemeEditor {
  const ThemeEditor(this.r, this.focus);
  final ReadingSession r;
  final FocusProfile focus;

  ReadingSettings get look => r.look;
  FocusCollection get _collection => focus.collection;
  bool get _own => r.focus && _collection.own;
  FocusDesign? get ownCopy =>
      _own && _collection.current.name != null ? _collection.current : null;

  PageTheme get theme =>
      _own ? _collection.current.preset.nearest.$1 : look.theme;
  PageShade shadeOf(BuildContext context) => !_own
      ? PageTone.shadeOf(context, look)
      : _collection.current.preset.nearest.$2
      ? PageShade.light
      : PageShade.dark;

  void chooseTheme(PageTheme next) {
    Haptics.set();
    r.restyle((look) => look.chooseTheme(next));
    if (_collection.own) focus.change((c) => c.followTheme());
  }

  void chooseShade(PageShade next) {
    Haptics.set();
    final nearest = theme;
    r.restyle(
      (look) => look
        ..chooseTheme(nearest)
        ..chooseShade(next),
    );
    if (_own) focus.change((c) => c.followTheme());
  }

  void chooseTurn(PageTurn next) {
    Haptics.set();
    r.restyle((look) {
      look.choose('layout', next == PageTurn.scroll ? 'scroll' : 'pages');
      if (next != PageTurn.scroll) look.choose('turn', next.name);
    });
  }

  void chooseCopy(FocusDesign copy) {
    Haptics.set();
    focus.change((c) => c.select(c.items.indexOf(copy)));
  }

  SizeSteps get sizes => r.focus ? SizeSteps.word : SizeSteps.page;
  double get size =>
      r.focus ? _collection.current.value(FocusDial.size) / 100 : look.scale;

  void resize(double next) {
    Haptics.step(next, low: sizes.stops.first, high: sizes.stops.last);
    if (r.focus) {
      final points = (next * 100).round();
      focus.update(focus.design.set(FocusDial.size, points));
    } else {
      r.restyle((look) => look.choose('textScale', next.toStringAsFixed(2)));
    }
  }

  int get brightness =>
      r.focus ? _collection.brightness : _collection.pageBrightness;

  void light(int next) {
    if (next == brightness) return;
    Haptics.step(next, low: 12, high: 100);
    focus.brightness(next);
  }

  void chooseFont(String font) {
    Haptics.set();
    r.restyle((look) {
      final known = r.fonts?.catalog?.stamp(font) ?? font;
      look
        ..choose('font', known == look.theme.font ? null : known)
        ..choose('focusFont', null);
    });
    if (_own) {
      focus.update(
        focus.design.withFont(font == 'newsreader' ? 'serif' : look.font),
      );
    }
  }

  bool get bold =>
      _own ? _collection.current.value(FocusDial.weight) >= 6 : look.bold;

  void embolden({required bool on}) {
    Haptics.set();
    r.restyle(
      (look) => look.choose(
        'bold',
        on == look.theme.bold ? null : (on ? 'on' : 'off'),
      ),
    );
    if (_own) {
      focus.update(focus.design.set(FocusDial.weight, on ? 7 : 5));
    }
  }

  void space(
    String key,
    double next, {
    required double low,
    required double high,
  }) {
    Haptics.step(next, low: low, high: high);
    r.restyle(
      (look) => look.choose(key, ((next * 1000).round() / 1000).toString()),
    );
    if (_own && key == 'letters') {
      focus.update(focus.design.set(FocusDial.tracking, (next * 100).round()));
    }
  }

  void justify({required bool on}) {
    Haptics.set();
    r.restyle((look) => look.choose('justify', on ? 'on' : 'off'));
  }

  bool get customized =>
      look.adjustments(look.theme).isNotEmpty ||
      r.focus && (guide != GuideColor.none || lines || look.words > 1);

  void reset() {
    Haptics.set();
    r.restyle((look) => look.resetTheme());
    if (!r.focus) return;
    r.adjust('focusWords', '1');
    if (_own) focus.change((c) => c.followTheme());
    focus.update(
      focus.design
          .guide(on: false)
          .toggle(FocusMark.highlight, false)
          .tint(FocusInk.accent, null),
    );
  }

  GuideColor? get guide => GuideColor.of(_collection.current);

  void chooseGuide(GuideColor next) {
    Haptics.set();
    final on = next != GuideColor.none;
    final marked = focus.design.toggle(FocusMark.highlight, on);
    focus.update(on ? marked.tint(FocusInk.accent, next.value) : marked);
  }

  bool get lines => _collection.current.guided;

  void drawLines({required bool on}) {
    Haptics.set();
    focus.update(focus.design.guide(on: on));
  }

  void linger({required bool on}) {
    Haptics.set();
    r.adjust('focusPause', on ? 'on' : 'off');
  }

  void speak({required bool on}) {
    Haptics.set();
    r.adjust('focusVoice', on ? 'on' : 'off');
  }
}
