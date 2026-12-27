import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/reader_fonts.dart';
import '../../data/reading_settings.dart';
import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../../ui/reader_slider.dart';
import '../../ui/unbroken.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../navigation.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import '../typefaces.dart';
import 'settings_pill.dart';

class WideTheme extends StatelessWidget {
  const WideTheme(this.session, this.style, this.more, {super.key});
  final LibrarySession session;
  final DeviceStyle style;
  final List<Widget> more;

  @override
  Widget build(BuildContext context) {
    final w = context.words, look = style.settings;
    void adjust(String key, String value) =>
        style.change((s) => s.set(key, value));
    return PhoneSettingsPage(w.phoneThemeText, [
      LayoutBuilder(
        builder: (context, box) {
          final abreast = PaneColumns.fit(context, box.maxWidth);
          return PaneColumns(
            [PagePreview(look, session.fonts, height: abreast ? 590 : 330)],
            [
              ThemeSwatches(
                look.appearance,
                (next) => style.change((s) => s.chooseAppearance(next)),
                key: const ValueKey(PhoneSetting.appTheme),
              ),
              SizeSlider(
                look.scale,
                (next) => adjust('textScale', next.toString()),
                key: const ValueKey(PhoneSetting.textSize),
              ),
              FontTiles(
                session.fonts,
                look.get('font') ?? 'newsreader',
                (next) => adjust('font', next),
                key: const ValueKey(PhoneSetting.font),
              ),
              ...more,
            ],
          );
        },
      ),
    ]);
  }
}

class SettingsPart extends StatelessWidget {
  const SettingsPart(
    this.title, {
    required this.child,
    this.value,
    this.note,
    this.below = 18,
    super.key,
  });
  final String title;
  final double below;
  final String? value, note;
  final Widget child;

  @override
  Widget build(BuildContext context) => PhoneGroup(
    [
      Padding(
        padding: EdgeInsets.fromLTRB(18, 14, 18, below),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 14,
          children: [
            Row(
              spacing: 12,
              children: [
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      title,
                      PhoneType.row,
                      weight: FontWeight.w600,
                      tracking: -.2,
                    ),
                  ),
                ),
                if (value case final now?)
                  text(now, PhoneType.row, tracking: -.2, color: muted),
              ],
            ),
            child,
          ],
        ),
      ),
    ],
    footer: note,
    after: 20,
  );
}

class PagePreview extends StatefulWidget {
  const PagePreview(this.look, this.fonts, {required this.height, super.key});
  final ReadingSettings look;
  final ReaderFonts fonts;
  final double height;

  @override
  State<PagePreview> createState() => _PagePreviewState();
}

class _PagePreviewState extends State<PagePreview> {
  late String _font = widget.look.font;
  late Future<String?> _family = widget.fonts.load(_font);

  @override
  void didUpdateWidget(PagePreview old) {
    super.didUpdateWidget(old);
    if (widget.look.font == _font) return;
    _font = widget.look.font;
    _family = widget.fonts.load(_font);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final colors = PageTone.from(context, widget.look).palette(context);
    return Padding(
      padding: const EdgeInsets.only(bottom: 20),
      child: Semantics(
        container: true,
        label: w.settingsPreview,
        child: Container(
          height: widget.height,
          padding: const EdgeInsets.fromLTRB(30, 28, 30, 0),
          clipBehavior: Clip.antiAlias,
          decoration: ShapeDecoration(
            color: preferenceSurface(context),
            shape: const RoundedSuperellipseBorder(
              borderRadius: BorderRadius.all(Radius.circular(24)),
            ),
          ),
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: colors.background,
              borderRadius: const BorderRadius.vertical(
                top: Radius.circular(10),
              ),
              boxShadow: const [
                BoxShadow(color: Color(0x59000000), blurRadius: 26),
              ],
            ),
            child: Padding(
              padding: const EdgeInsets.fromLTRB(34, 34, 34, 0),
              child: FutureBuilder(
                future: _family,
                builder: (context, found) =>
                    _page(context, found.data, colors.ink),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _page(BuildContext context, String? family, Color ink) {
    final w = context.words, look = widget.look;
    final size = 19 * look.scale;
    final own = type(
      size,
      book: look.serif,
      bold: look.bold,
      height: 1.5,
      color: ink,
    );
    final body = family == null ? own : own.copyWith(fontFamily: family);
    final paragraphs = w.wideThemePreviewPage.split('\n\n');
    return ExcludeSemantics(
      child: LayoutBuilder(
        builder: (context, box) {
          final line = MediaQuery.textScalerOf(context).scale(size) * 1.5;
          return Unbroken.of(
            context,
            Text.rich(
              TextSpan(
                children: [
                  TextSpan(
                    text: '${w.wideThemePreviewTitle}\n',
                    style: body.copyWith(
                      fontSize: size * 1.5,
                      height: 2,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  for (final (i, words) in paragraphs.indexed)
                    TextSpan(text: '${i == 0 ? '' : '\n\u2003'}$words'),
                ],
              ),
              style: body,
              maxLines: math.max(3, (box.maxHeight / line).floor() - 1),
              overflow: TextOverflow.clip,
            ),
          );
        },
      ),
    );
  }
}

class ThemeSwatches extends StatelessWidget {
  const ThemeSwatches(this.current, this.choose, {super.key});
  final Appearance current;
  final ValueChanged<Appearance> choose;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SettingsPart(
      w.settingsAppTheme,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 12,
        children: [
          for (final (look, name, tones) in [
            (Appearance.dark, w.settingsModeDark, Tones.phoneDark),
            (Appearance.paper, w.settingsModePaper, Tones.paper),
            (Appearance.contrast, w.settingsHighContrast, Tones.contrast),
          ])
            Expanded(
              child: _Swatch(
                name,
                tones,
                () => choose(look),
                chosen: look == current,
              ),
            ),
        ],
      ),
    );
  }
}

class _Chosen extends StatelessWidget {
  const _Chosen(this.child, {required this.chosen, required this.radius});
  final Widget child;
  final bool chosen;
  final double radius;

  static const _apart = 3.0, _line = 2.5, _away = 4.0;

  @override
  Widget build(BuildContext context) {
    final here = keyFocused(context);
    return Stack(
      clipBehavior: Clip.none,
      fit: StackFit.passthrough,
      children: [
        _tile(context),
        if (here)
          Positioned.fill(
            left: -_away,
            top: -_away,
            right: -_away,
            bottom: -_away,
            child: IgnorePointer(
              child: DecoratedBox(
                decoration: ShapeDecoration(
                  shape: RoundedSuperellipseBorder(
                    borderRadius: BorderRadius.circular(
                      radius + _apart + _line + _away,
                    ),
                    side: BorderSide(
                      width: _line,
                      color: Tones.of(context).ink,
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }

  Widget _tile(BuildContext context) => AnimatedContainer(
    duration: motion(context, 180),
    padding: const EdgeInsets.all(_apart),
    decoration: ShapeDecoration(
      shape: RoundedSuperellipseBorder(
        borderRadius: BorderRadius.circular(radius + _apart + _line),
        side: BorderSide(
          width: _line,
          color: chosen ? GlassSurface.selection(context) : Colors.transparent,
        ),
      ),
    ),
    child: child,
  );
}

class _Swatch extends StatelessWidget {
  const _Swatch(this.name, this.tones, this.run, {required this.chosen});
  final String name;
  final Tones tones;
  final VoidCallback run;
  final bool chosen;

  Widget _bar(double share, double alpha) => FractionallySizedBox(
    alignment: AlignmentDirectional.centerStart,
    widthFactor: share,
    child: Container(
      height: 5,
      decoration: BoxDecoration(
        color: tones.ink.withValues(alpha: alpha),
        borderRadius: BorderRadius.circular(3),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) => Semantics(
    selected: chosen,
    inMutuallyExclusiveGroup: true,
    child: Press(
      name,
      run,
      Column(
        spacing: 7,
        children: [
          _Chosen(
            radius: 14,
            chosen: chosen,
            Container(
              height: 84,
              padding: const EdgeInsets.fromLTRB(13, 10, 13, 12),
              decoration: ShapeDecoration(
                color: tones.canvas,
                shape: RoundedSuperellipseBorder(
                  borderRadius: const BorderRadius.all(Radius.circular(14)),
                  side: BorderSide(
                    color: Tones.of(context).ink.withValues(alpha: .16),
                  ),
                ),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 6,
                children: [
                  Expanded(
                    child: Text(
                      'Aa',
                      textScaler: TextScaler.noScaling,
                      style: type(
                        27,
                        book: true,
                        weight: FontWeight.w600,
                        height: 1.1,
                        color: tones.ink,
                      ),
                    ),
                  ),
                  _bar(1, .5),
                  _bar(.62, .5),
                ],
              ),
            ),
          ),
          text(
            name,
            PhoneText.second.size,
            tracking: -.1,
            align: TextAlign.center,
            weight: chosen ? FontWeight.w600 : null,
          ),
        ],
      ),
      radius: 19,
      grow: false,
      solidFocus: true,
    ),
  );
}

class SizeSlider extends StatelessWidget {
  const SizeSlider(this.scale, this.choose, {super.key});
  final double scale;
  final ValueChanged<double> choose;

  static const stops = [.92, 1.0, 1.2, 1.35];

  @override
  Widget build(BuildContext context) {
    final w = context.words, ink = Tones.of(context).ink;
    final accent = GlassSurface.selection(context);
    final names = [
      w.settingsSizeSmall,
      w.settingsSizeMedium,
      w.settingsSizeLarge,
      w.settingsSizeLarger,
    ];
    final exact = stops.indexWhere((stop) => (stop - scale).abs() < .01);
    final near = [
      for (final (i, stop) in stops.indexed) ((stop - scale).abs(), i),
    ].reduce((a, b) => a.$1 <= b.$1 ? a : b).$2;
    Widget letter(double size) => ExcludeSemantics(
      child: Text(
        'A',
        textScaler: TextScaler.noScaling,
        style: type(size, height: 1, color: Tones.of(context).ink),
      ),
    );
    return SettingsPart(
      w.settingsTextSize,
      value: exact < 0 ? w.readerCustom : names[exact],
      child: Row(
        spacing: 12,
        children: [
          letter(15),
          Expanded(
            child: Semantics(
              label: w.settingsTextSize,
              child: SliderTheme(
                data: SliderThemeData(
                  trackHeight: 5,
                  activeTrackColor: accent,
                  thumbColor: accent,
                  inactiveTrackColor: ink.withValues(alpha: .24),
                  activeTickMarkColor: Colors.white,
                  inactiveTickMarkColor: ink.withValues(alpha: .75),
                  tickMarkShape: const RoundSliderTickMarkShape(
                    tickMarkRadius: 3,
                  ),
                ),
                child: ReaderSlider(
                  value: near.toDouble(),
                  max: stops.length - 1,
                  divisions: stops.length - 1,
                  padding: const EdgeInsets.symmetric(vertical: 12),
                  semanticFormatterCallback: (value) => names[value.round()],
                  onChanged: (value) => choose(stops[value.round()]),
                ),
              ),
            ),
          ),
          letter(27),
        ],
      ),
    );
  }
}

class FontTiles extends StatefulWidget {
  const FontTiles(this.fonts, this.current, this.choose, {super.key});
  final ReaderFonts fonts;
  final String current;
  final ValueChanged<String> choose;

  @override
  State<FontTiles> createState() => _FontTilesState();
}

class _FontTilesState extends State<FontTiles> {
  late final _own = widget.fonts.ensure();

  Future<void> _manage() async {
    await openPreference<void>(
      context,
      Typefaces(widget.fonts),
      location: const ReaderLocation(['settings', 'fonts'], 'Fonts'),
    );
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: _own,
    builder: (context, found) {
      final catalog = widget.fonts.catalog ?? found.data;
      final now = catalog?.current(widget.current) ?? widget.current;
      final choices = {
        'newsreader': 'Newsreader',
        'inter': 'Inter',
        for (final name in catalog?.families.keys ?? const <String>[])
          'font:$name': name,
      };
      return SettingsPart(
        context.words.phoneFont,
        below: 0,
        note: context.words.phoneTextNote,
        child: Column(
          spacing: 6,
          children: [
            for (var i = 0; i < choices.length; i += 2)
              Row(
                spacing: 6,
                children: [
                  for (final choice in choices.entries.skip(i).take(2))
                    Expanded(
                      child: _FontTile(
                        choice.value,
                        widget.fonts,
                        choice.key,
                        () => widget.choose(choice.key),
                        chosen: choice.key == now,
                      ),
                    ),
                  if (i + 1 == choices.length)
                    const Expanded(child: SizedBox.shrink()),
                ],
              ),
            PhoneRow(
              context.words.settingsYourFonts,
              key: const ValueKey(PhoneSetting.ownFonts),
              inset: false,
              onTap: _manage,
            ),
          ],
        ),
      );
    },
  );
}

class _FontTile extends StatefulWidget {
  const _FontTile(
    this.name,
    this.fonts,
    this.choice,
    this.run, {
    required this.chosen,
  });
  final String name, choice;
  final ReaderFonts fonts;
  final VoidCallback run;
  final bool chosen;

  @override
  State<_FontTile> createState() => _FontTileState();
}

class _FontTileState extends State<_FontTile> {
  late final _family = widget.fonts.load(widget.choice);

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Semantics(
      selected: widget.chosen,
      inMutuallyExclusiveGroup: true,
      child: Press(
        widget.name,
        widget.run,
        _Chosen(
          chosen: widget.chosen,
          radius: 14,
          Container(
            constraints: const BoxConstraints(minHeight: 56),
            alignment: Alignment.center,
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            decoration: BoxDecoration(
              color: tone.ink.withValues(alpha: .07),
              borderRadius: BorderRadius.circular(14),
            ),
            child: FutureBuilder(
              future: _family,
              builder: (context, found) {
                final own = type(
                  21,
                  book: widget.choice != 'inter',
                  color: tone.ink,
                );
                return FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Text(
                    widget.name,
                    maxLines: 1,
                    style: switch (found.data) {
                      final family? => own.copyWith(fontFamily: family),
                      null => own,
                    },
                  ),
                );
              },
            ),
          ),
        ),
        radius: 19,
        grow: false,
        solidFocus: true,
      ),
    );
  }
}
