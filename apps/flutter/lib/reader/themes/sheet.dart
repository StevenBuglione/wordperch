import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../domain/page_theme.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/foot_room.dart';
import '../../ui/glass_menu.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/reading_tray.dart' show readingResize;
import '../../ui/sheet_pull.dart';
import '../../ui/symbol_view.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../focus/palette.dart';
import '../focus/profile.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_room.dart';
import '../page_tone.dart';
import '../reading_session.dart';
import 'controls.dart';
import 'customize.dart';
import 'dress.dart';
import 'editor.dart';
import 'pages.dart';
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
    constraints: BoxConstraints(
      maxWidth: displayOf(context).short ? double.infinity : 540,
    ),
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
    final size = _panel.currentContext?.size;
    widget.profile.covered =
        (displayOf(context).short ? size?.width : size?.height) ?? 0;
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
              if (popped) return;
              SheetPull.away(context)
                  ? Navigator.pop(context)
                  : _show(customize: false);
            },
            child: _placed(context),
          ),
        ),
      );
    },
  );

  Widget _placed(BuildContext context) {
    final safe = MediaQuery.viewPaddingOf(context).bottom;
    final edges = EdgeInsets.fromLTRB(
      8,
      4,
      8,
      FootRoom.over(safe, otherwise: 8),
    );
    if (!displayOf(context).short) {
      return Padding(padding: edges, child: _surface());
    }
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      excludeFromSemantics: true,
      onTap: () => Navigator.pop(context),
      child: Align(
        alignment: AlignmentDirectional.bottomEnd,
        heightFactor: 1,
        child: GestureDetector(
          excludeFromSemantics: true,
          onTap: () {},
          child: Container(width: 376, padding: edges, child: _surface()),
        ),
      ),
    );
  }

  ({Color paper, Color ink}) _page(BuildContext context) {
    final look = widget.r.look, page = PageTone.from(context, look);
    final focus = widget.profile.collection;
    if (widget.r.focus && focus.own) {
      final paint = FocusPaint(focus.dressed(focusDress(look, page)));
      return (paper: paint.background, ink: paint.text);
    }
    final colors = page.palette(context);
    return (paper: colors.background, ink: colors.ink);
  }

  Widget _surface() => GlassSurface(
    radius: UiCorner.floating,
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
              child: SheetPages(
                deeper: customizing,
                child: _Page(this, customize: customizing),
              ),
            ),
          ),
        ),
      ),
    ),
  );

  Widget _body(BuildContext context, {required bool customize}) {
    final height = MediaQuery.sizeOf(context).height;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight:
            height *
            (displayOf(context).short
                ? 1
                : customize && !_largeText(context)
                ? .57
                : .62),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          _heading(context, customize: customize),
          Flexible(
            child: SingleChildScrollView(
              padding: EdgeInsets.fromLTRB(18, 0, 18, customize ? 4 : 22),
              child: customize ? ThemeCustomize(edit) : _choices(context),
            ),
          ),
        ],
      ),
    );
  }

  bool _largeText(BuildContext context) =>
      MediaQuery.textScalerOf(context).scale(17) > 24;

  Widget _heading(BuildContext context, {required bool customize}) {
    final w = context.words;
    return Padding(
      padding: const EdgeInsets.fromLTRB(14, 14, 14, 12),
      child: Row(
        spacing: 10,
        children: [
          if (customize)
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
                  customize ? w.rsvpCustomize : w.readerThemesSettings,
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
    final r = widget.r;
    final copies = r.focus
        ? widget.profile.collection.copies.toList()
        : const <Never>[];
    final controls = [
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
    ];
    final themes = [
      ThemeTiles(edit),
      if (copies.isNotEmpty) ...[gap(10), SavedLooks(edit, copies)],
    ];
    final more = [
      if (!r.listening) ...[gap(14), _customize(context)],
    ];
    final original = r.edition.layout == 'pdf' ? OriginalPages(r) : null;
    return _stack([?original, ...controls, gap(8), ...themes, ...more]);
  }

  Widget _stack(List<Widget> children) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: children,
  );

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
        child: MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.5,
          child: text(w.rsvpCustomize, 17, bold: true, tracking: -.3),
        ),
      ),
      feel: true,
      grow: false,
    );
  }

  Widget _turn(BuildContext context) {
    final w = context.words, now = pageTurnOf(context, edit.look);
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
              GlassMenuItem(turn, name(turn), switch (turn) {
                PageTurn.slide => Icons.view_carousel_outlined,
                PageTurn.curl => Icons.note_outlined,
                PageTurn.fade => Icons.gradient,
                PageTurn.scroll => Icons.swipe_vertical_outlined,
              }, checked: turn == now),
          ],
        );
        if (next != null && mounted) edit.chooseTurn(next);
      },
    );
  }

  Widget _shade(BuildContext context) {
    final w = context.words, now = edit.shadeOf(context);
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
              GlassMenuItem(shade, shadeName(w, shade), switch (shade) {
                PageShade.light => Icons.light_mode_outlined,
                PageShade.dark => Icons.dark_mode_outlined,
                PageShade.match => Icons.contrast,
              }, checked: shade == now),
          ],
        );
        if (next != null && mounted) edit.chooseShade(next);
      },
    );
  }
}

class _Page extends StatelessWidget {
  const _Page(this.sheet, {required this.customize});
  final _ThemesSheetState sheet;
  final bool customize;

  @override
  Widget build(BuildContext context) =>
      sheet._body(context, customize: customize);
}
