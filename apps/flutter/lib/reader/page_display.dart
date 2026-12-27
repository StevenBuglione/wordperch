import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/leave_page.dart';
import '../ui/reader_segments.dart';
import '../ui/reader_sheet.dart';
import '../ui/reader_slider.dart';
import '../ui/reading_tray.dart';
import '../ui/wp_glyph.dart';

import 'display_options.dart';
import 'i18n/language.dart';
import 'page_room.dart';
import 'page_typography.dart';
import 'reading_session.dart';

class PageDisplay extends StatefulWidget {
  const PageDisplay(this.reader, {super.key});
  final ReadingSession reader;

  @override
  State<PageDisplay> createState() => _PageDisplayState();
}

class _PageDisplayState extends State<PageDisplay> {
  bool typography = false;

  Future<void> customize() async {
    if (!floatingTray(context)) {
      setState(() => typography = true);
      return;
    }
    final done = await showReaderSheet<bool>(
      context: context,
      backgroundColor: Colors.transparent,
      barrierColor: const Color(0x99000000),
      timing: SheetMotion.preview,
      builder: (_) => ListenableBuilder(
        listenable: widget.reader,
        builder: (context, _) => PageTypography(widget.reader, fullSheet: true),
      ),
    );
    if (done == true && mounted && ModalRoute.isCurrentOf(context) == true) {
      leavePage(context);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final r = widget.reader;
    return ReadingTray(
      title: typography ? w.clientPageLayout : w.settingsDisplay,
      closeLabel: w.commonClose,
      backLabel: w.commonBack,
      back: typography ? () => setState(() => typography = false) : null,
      child: ListenableBuilder(
        listenable: r,
        builder: (context, _) =>
            typography ? PageTypography(r) : _Controls(r, customize),
      ),
    );
  }
}

class _Controls extends StatelessWidget {
  const _Controls(this.reader, this.customize);
  final ReadingSession reader;
  final VoidCallback customize;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final look = reader.look;
    final phone = floatingTray(context);
    final roomy = roomyTray(context);
    Widget theme(PageTone page, String label) => Expanded(
      child: _Sample(
        tone: page,
        selected: PageTone.of(context, reader) == page,
        label: label,
        serif: look.serif,
        choose: () => reader.adjust('theme', page.name),
      ),
    );
    final controls = <Widget>[
      ReaderSegments<bool>(
        prominent: roomy,
        values: {false: w.readerScroll, true: w.readerPages},
        selected: pagesTurn(context, look),
        choose: (paged) => reader.adjust('layout', paged ? 'pages' : 'scroll'),
      ),
      gap(roomy ? 12 : 6),
      _TypeScale(reader),
    ];
    final samples = Column(
      children: [
        Row(
          spacing: 10,
          children: [
            theme(PageTone.night, w.readerThemeNight),
            theme(PageTone.graphite, w.readerThemeGraphite),
          ],
        ),
        gap(10),
        Row(
          spacing: 10,
          children: [
            theme(PageTone.sepia, w.readerThemeSepia),
            theme(PageTone.paper, w.readerThemePaper),
          ],
        ),
      ],
    );
    final layout = Press(
      w.clientPageLayout,
      customize,
      Container(
        constraints: BoxConstraints(minHeight: phone ? 60 : 52),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        decoration: pane(
          fill: phone && tone == Tones.phoneDark
              ? tone.ink.withValues(alpha: .16)
              : tone.control,
        ),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            WpGlyph(Icons.tune, size: phone ? 24 : 20, color: tone.ink),
            gap(8),
            Flexible(
              child: text(
                w.clientPageLayout,
                roomy
                    ? 20
                    : phone
                    ? 17
                    : 16,
                bold: true,
                tracking: phone ? -.4 : 0,
              ),
            ),
          ],
        ),
      ),
      grow: false,
    );
    final split =
        MediaQuery.sizeOf(context).height < 540 &&
        MediaQuery.sizeOf(context).width >= 700 &&
        MediaQuery.textScalerOf(context).scale(16) <= 20;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!look.available) Text(w.clientDisplaySettingsWillLastUntilYouClose),
        if (reader.edition.layout == 'pdf') OriginalPages(reader),
        if (split)
          Row(
            spacing: 20,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [...controls, gap(16), layout],
                ),
              ),
              Expanded(child: samples),
            ],
          )
        else ...[
          ...controls,
          gap(roomy ? 14 : 8),
          samples,
          gap(16),
          layout,
        ],
      ],
    );
  }
}

class _Sample extends StatelessWidget {
  const _Sample({
    required this.tone,
    required this.label,
    required this.selected,
    required this.serif,
    required this.choose,
  });
  final PageTone tone;
  final bool selected, serif;
  final String label;
  final VoidCallback choose;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final sample = tone.palette(context);
    final roomy = roomyTray(context);
    final phone = floatingTray(context);
    return Semantics(
      selected: selected,
      child: Tooltip(
        message: label,
        excludeFromSemantics: true,
        child: Press(
          label,
          choose,
          AnimatedContainer(
            duration: motion(context, 210),
            curve: curve,
            padding: const EdgeInsets.all(3),
            decoration: BoxDecoration(
              color: sample.background,
              borderRadius: BorderRadius.circular(18),
            ),
            foregroundDecoration: BoxDecoration(
              borderRadius: BorderRadius.circular(18),
              border: Border.all(
                color: selected ? ink : ink.withValues(alpha: .12),
                width: selected ? 2.5 : 1,
              ),
            ),
            child: Stack(
              alignment: Alignment.center,
              children: [
                Padding(
                  padding: EdgeInsets.symmetric(
                    vertical: roomy ? 12 : 11,
                    horizontal: 10,
                  ),
                  child: Column(
                    children: [
                      Text(
                        context.words.clientAa,
                        style: type(
                          phone ? 30 : 29,
                          book: serif,
                          color: sample.ink,
                          height: 1.12,
                        ),
                      ),
                      gap(3),
                      Text(
                        label,
                        textAlign: TextAlign.center,
                        style: type(
                          roomy ? 15 : onPhone(context, 13, 14),
                          color: sample.ink,
                          weight: FontWeight.w500,
                        ),
                      ),
                    ],
                  ),
                ),
                if (selected &&
                    (!phone ||
                        MediaQuery.textScalerOf(context).scale(15) <= 19))
                  PositionedDirectional(
                    end: 10,
                    top: 10,
                    child: WpGlyph(Icons.check, size: 15, color: sample.ink),
                  ),
              ],
            ),
          ),
          radius: 18,
          grow: false,
        ),
      ),
    );
  }
}

class _TypeScale extends StatelessWidget {
  const _TypeScale(this.reader);
  final ReadingSession reader;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final ink = Tones.of(context).ink;
    final value = reader.look.scale;
    void apply(double v) =>
        reader.adjust('textScale', v.clamp(.5, 2.0).toStringAsFixed(2));
    Widget step(bool increase) => IconButton(
      constraints: const BoxConstraints(minHeight: 46, minWidth: 46),
      tooltip: increase ? w.readerLarger : w.readerSmaller,
      onPressed: increase
          ? (value < 2 ? () => apply(value + .05) : null)
          : (value > .5 ? () => apply(value - .05) : null),
      icon: Text(
        'A',
        style: TextStyle(
          color: (increase ? value < 2 : value > .5)
              ? ink
              : ink.withValues(alpha: .45),
          fontSize: increase ? 24 : 15,
          fontWeight: FontWeight.w500,
        ),
      ),
    );
    return Row(
      children: [
        step(false),
        Expanded(
          child: Semantics(
            label: w.settingsTextSize,
            child: SliderTheme(
              data: SliderTheme.of(context).copyWith(
                thumbShape: floatingTray(context)
                    ? ReadingThumb(
                        animate: !MediaQuery.disableAnimationsOf(context),
                      )
                    : null,
                overlayShape: floatingTray(context)
                    ? SliderComponentShape.noOverlay
                    : null,
                trackHeight: 5,
                tickMarkShape: SliderTickMarkShape.noTickMark,
              ),
              child: ReaderSlider(
                min: .5,
                max: 2,
                divisions: 30,
                value: value,
                activeColor: ink,
                inactiveColor: ink.withValues(alpha: .22),
                label: context.words.readerChapterShare((value * 100).round()),
                semanticFormatterCallback: (v) =>
                    context.words.readerChapterShare((v * 100).round()),
                onChanged: apply,
              ),
            ),
          ),
        ),
        step(true),
      ],
    );
  }
}
