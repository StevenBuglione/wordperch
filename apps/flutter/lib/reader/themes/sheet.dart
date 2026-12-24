import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../domain/page_theme.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/reading_tray.dart' show readingResize;
import '../../ui/symbol_view.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../focus/palette.dart';
import '../focus/profile.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_tone.dart';
import '../reading_session.dart';
import 'controls.dart';
import 'customize.dart';
import 'dress.dart';
import 'editor.dart';
import 'tiles.dart';

Future<void> showThemes(
  BuildContext context,
  LibrarySession session,
  ReadingSession r,
) async {
  final profile = session.focusProfile;
  if (r.focus) r.pause();
  await showReaderSheet<void>(
    context: context,
    backgroundColor: Colors.transparent,
    constraints: const BoxConstraints(maxWidth: 540),
    showsBehind: true,
    builder: (_) => ThemesSheet(r, profile),
  );
  profile.covered = 0;
}

class ThemesSheet extends StatefulWidget {
  const ThemesSheet(this.r, this.profile, {super.key});
  final ReadingSession r;
  final FocusProfile profile;

  @override
  State<ThemesSheet> createState() => _ThemesSheetState();
}

class _ThemesSheetState extends State<ThemesSheet> {
  late final edit = ThemeEditor(widget.r, widget.profile);
  final _panel = GlobalKey();
  bool customizing = false;

  @override
  void initState() {
    super.initState();
    _measure();
  }

  void _measure() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted || !widget.r.focus) return;
    if (ModalRoute.of(context)?.animation?.status == AnimationStatus.reverse) {
      return;
    }
    widget.profile.covered = _panel.currentContext?.size?.height ?? 0;
  });

  void _show({required bool customize}) =>
      setState(() => customizing = customize);

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([widget.r, widget.profile]),
    builder: (context, _) {
      final page = _page(context);
      final tone = pageControlsTone(context, page.paper);
      return ToneScope(
        tone,
        child: Theme(
          data: readerTheme(tone, phone: true),
          child: PopScope<void>(
            canPop: !customizing,
            onPopInvokedWithResult: (popped, _) {
              if (!popped) _show(customize: false);
            },
            child: Padding(
              padding: const EdgeInsets.fromLTRB(8, 4, 8, 8),
              child: _surface(context, page, tone),
            ),
          ),
        ),
      );
    },
  );

  ({Color paper, Color ink}) _page(BuildContext context) {
    final look = widget.r.look, page = PageTone.from(look);
    final focus = widget.profile.collection;
    if (widget.r.focus && focus.own) {
      final paint = FocusPaint(focus.dressed(focusDress(look, page)));
      return (paper: paint.background, ink: paint.text);
    }
    final colors = page.palette(context);
    return (paper: colors.background, ink: colors.ink);
  }

  Widget _surface(
    BuildContext context,
    ({Color paper, Color ink}) page,
    Tones tone,
  ) {
    final light = tone == Tones.paper;
    final raised = tone == Tones.contrast
        ? tone.raised
        : Color.alphaBlend(
            page.ink.withValues(alpha: light ? .055 : .085),
            page.paper,
          );
    return AnimatedContainer(
      duration: motion(context, 220),
      clipBehavior: Clip.antiAlias,
      decoration: ShapeDecoration(
        color: raised,
        shape: RoundedSuperellipseBorder(
          borderRadius: BorderRadius.circular(UiCorner.floating),
          side: BorderSide(color: tone.ink.withValues(alpha: .1), width: .6),
        ),
        shadows: const [
          BoxShadow(
            color: Color(0x33000000),
            blurRadius: 32,
            offset: Offset(0, 6),
          ),
        ],
      ),
      child: Material(
        type: MaterialType.transparency,
        child: readingResize(
          motion(context, 320),
          child: NotificationListener<SizeChangedLayoutNotification>(
            onNotification: (_) {
              _measure();
              return true;
            },
            child: SizeChangedLayoutNotifier(
              child: KeyedSubtree(
                key: _panel,
                child: Builder(builder: _body),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _body(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: height * (customizing && !_largeText(context) ? .57 : .62),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          _heading(context),
          Flexible(
            child: SingleChildScrollView(
              key: ValueKey(customizing),
              padding: EdgeInsets.fromLTRB(18, 0, 18, customizing ? 4 : 22),
              child: customizing ? ThemeCustomize(edit) : _choices(context),
            ),
          ),
        ],
      ),
    );
  }

  bool _largeText(BuildContext context) =>
      MediaQuery.textScalerOf(context).scale(17) > 24;

  Widget _heading(BuildContext context) {
    final w = context.words;
    return Padding(
      padding: const EdgeInsets.fromLTRB(14, 14, 14, 12),
      child: Row(
        spacing: 10,
        children: [
          if (customizing)
            RoundTool(
              w.commonBack,
              Icons.chevron_left,
              () => _show(customize: false),
            )
          else
            const SizedBox(width: 0),
          Expanded(
            child: Semantics(
              header: true,
              child: MediaQuery.withClampedTextScaling(
                maxScaleFactor: 1.35,
                child: text(
                  customizing ? w.rsvpCustomize : w.readerThemesSettings,
                  20,
                  bold: true,
                  tracking: -.45,
                ),
              ),
            ),
          ),
          RoundTool(
            w.commonClose,
            Icons.close_rounded,
            () => Navigator.pop(context),
          ),
        ],
      ),
    );
  }

  Widget _choices(BuildContext context) {
    final w = context.words, r = widget.r;
    final copies = r.focus
        ? widget.profile.collection.copies.toList()
        : const <Never>[];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (r.edition.layout == 'pdf') OriginalPages(r),
        if (r.listening)
          BrightnessRow(edit, beside: _shade(context))
        else ...[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 10,
            children: [
              Expanded(child: SizeButtons(edit)),
              if (!r.focus) _turn(context),
              _shade(context),
            ],
          ),
          gap(8),
          BrightnessRow(edit),
        ],
        gap(8),
        ThemeTiles(edit),
        if (copies.isNotEmpty) ...[gap(10), SavedLooks(edit, copies)],
        if (!r.listening) ...[gap(14), _customize(context)],
      ],
    );
  }

  Widget _customize(BuildContext context) {
    final w = context.words;
    return Press(
      w.rsvpCustomize,
      () => _show(customize: true),
      Container(
        constraints: const BoxConstraints(minHeight: 50),
        alignment: Alignment.center,
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
        decoration: ShapeDecoration(
          color: themeFill(context),
          shape: const StadiumBorder(),
        ),
        child: text(w.rsvpCustomize, 17, bold: true, tracking: -.3),
      ),
      feel: true,
      grow: false,
    );
  }

  Widget _turn(BuildContext context) {
    final w = context.words, now = edit.look.turn;
    String name(PageTurn turn) => switch (turn) {
      PageTurn.slide => w.readerTurnSlide,
      PageTurn.curl => w.readerTurnCurl,
      PageTurn.fade => w.readerTurnFade,
      PageTurn.scroll => w.readerTurnScroll,
    };
    return RoundChoice(
      w.readerTurnTitle,
      name(now),
      SymbolView(switch (now) {
        PageTurn.slide => WpSymbol.turnSlide,
        PageTurn.curl => WpSymbol.turnCurl,
        PageTurn.fade => WpSymbol.turnFade,
        PageTurn.scroll => WpSymbol.turnScroll,
      }, color: Tones.of(context).ink),
      (button) async {
        final next = await showGlassMenu<PageTurn>(
          button,
          dismiss: w.commonClose,
          heading: w.readerTurnTitle,
          width: 220,
          origin: AlignmentDirectional.bottomEnd,
          items: [
            for (final turn in PageTurn.values)
              GlassMenuItem(turn, name(turn), null, checked: turn == now),
          ],
        );
        if (next != null && mounted) edit.chooseTurn(next);
      },
    );
  }

  Widget _shade(BuildContext context) {
    final w = context.words, now = edit.shade;
    return RoundChoice(
      w.readerShade,
      shadeName(w, now),
      SymbolView(switch (now) {
        PageShade.light => WpSymbol.light,
        PageShade.dark => WpSymbol.dark,
        PageShade.match => WpSymbol.match,
      }, color: Tones.of(context).ink),
      (button) async {
        final next = await showGlassMenu<PageShade>(
          button,
          dismiss: w.commonClose,
          width: 240,
          origin: AlignmentDirectional.bottomEnd,
          items: [
            for (final shade in PageShade.values)
              GlassMenuItem(
                shade,
                shadeName(w, shade),
                null,
                checked: shade == now,
              ),
          ],
        );
        if (next != null && mounted) edit.chooseShade(next);
      },
    );
  }
}
