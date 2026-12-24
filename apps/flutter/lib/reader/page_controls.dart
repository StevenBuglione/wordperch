import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/faded_glass.dart';
import '../ui/glass_menu.dart';
import '../ui/wp_glyph.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'device_style.dart';
import 'display_options.dart';
import 'focus/progress.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'music/dock.dart';
import 'music/picker.dart';
import 'page_heading.dart';
import 'page_icons.dart';
import 'page_room.dart';
import 'page_timeline.dart';
import 'page_tone.dart';
import 'page_turn.dart';
import 'phone_reading_page.dart';
import 'places.dart';
import 'quiet_page.dart';
import 'reading_dock.dart';
import 'reading_session.dart';
import 'reading_tools.dart';

class PageControls extends StatelessWidget {
  const PageControls(
    this.session,
    this.book,
    this.r,
    this.places, {
    required this.expanded,
    required this.showModes,
    required this.switchModes,
    required this.hide,
    required this.reveal,
    required this.back,
    required this.find,
    required this.contents,
    required this.talk,
    required this.ask,
    required this.about,
    required this.notebook,
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final Places places;
  final bool expanded, showModes;
  final VoidCallback switchModes;
  final VoidCallback hide, reveal, back, find, contents;
  final VoidCallback? ask, talk, about, notebook;
  final Widget child;

  Future<void> more(
    BuildContext context,
    BuildContext anchor, {
    bool hasBookmark = false,
  }) async {
    final words = context.words;
    final saved = places.here(r) != null;
    final d = displayOf(context);
    final music = r.music;
    final tools = [
      if (d.mobile) ...[
        if (talk case final talk?) (Icons.graphic_eq, words.readerTalk, talk),
        if (session.reader.canAsk)
          (
            Icons.center_focus_strong,
            words.settingsXray,
            () => ReadingTools(session, book, r).xray(context),
          ),
        (
          Icons.text_fields,
          words.settingsDisplay,
          () => unawaited(ReadingTools(session, book, r).display(context)),
        ),
      ],
    ];
    final options = <(IconData, String, VoidCallback)>[
      ...tools,
      (Icons.search, words.clientFindInBook, find),
      if (!hasBookmark)
        (
          saved ? Icons.bookmark : Icons.bookmark_border,
          saved ? words.readerRemoveBookmark : words.clientAddBookmark,
          () async {
            await places.toggle(r);
            if (context.mounted && places.error != null) {
              toast(context, humanError(places.error!));
            }
          },
        ),
      if (music != null && music.offered)
        (
          Icons.music_note_outlined,
          music.on ? words.musicTitle : words.musicWhileReading,
          () => unawaited(
            music.on
                ? showMusicCard(
                    anchor,
                    music,
                    origin: AlignmentDirectional.topEnd,
                  )
                : openMusic(context, session, music.choices),
          ),
        ),
      if (notebook != null) (Icons.edit_note, words.readerNotebook, notebook!),
      if (about != null)
        (Icons.menu_book_outlined, words.readerAboutBook, about!),
    ];
    final choice = d.readerChrome
        ? await showGlassMenu<int>(
            anchor,
            dismiss: MaterialLocalizations.of(context).modalBarrierDismissLabel,
            items: [
              for (final (i, item) in options.indexed) ...[
                if (i == tools.length && i > 0 ||
                    i == tools.length + (hasBookmark ? 1 : 2))
                  null,
                GlassMenuItem(i, item.$2, item.$1),
              ],
            ],
          )
        : await showPanel<int>(
            context,
            Builder(
              builder: (c) => Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final (i, item) in options.indexed)
                    ListTile(
                      leading: WpGlyph(item.$1),
                      title: Text(item.$2),
                      onTap: () => Navigator.pop(c, i),
                    ),
                ],
              ),
            ),
          );
    if (context.mounted && choice != null) {
      hide();
      options[choice].$3();
    }
  }

  Widget _phone(BuildContext context) {
    void open(VoidCallback run) {
      hide();
      run();
    }

    final tools = ReadingTools(session, book, r);
    return PhoneReadingPage(
      r: r,
      title: book.title,
      shown: expanded,
      reveal: reveal,
      hide: hide,
      back: back,
      bookmark: BookmarkButton(places, r),
      more: (anchor) => more(context, anchor, hasBookmark: true),
      dock: (progress, {required resting}) => ReadingDock(
        r,
        contents: () => open(contents),
        display: (_) => open(() => tools.display(context)),
        xray: session.reader.canAsk
            ? () => open(() => tools.xray(context))
            : null,
        ask: ask == null ? null : () => open(ask!),
        talk: talk == null ? null : () => open(talk!),
        close: hide,
        choosing: reveal,
        resting: resting,
        progress: progress,
      ),
      child: child,
    );
  }

  @override
  Widget build(BuildContext context) {
    if (pageMeetsEdges(context)) return _phone(context);
    final d = displayOf(context), words = context.words;
    final settings = StyleScope.of(context)?.settings.chrome;
    final progress = showPageProgress(context);
    final ink = pageInk(r);
    void open(VoidCallback run) {
      hide();
      run();
    }

    Widget display() => pageButton(
      words.settingsDisplay,
      PageIcon.type,
      () => open(() => ReadingTools(session, book, r).display(context)),
    );
    final question = PhoneQuestionSlot.of(context);
    final anchored = centerPageHeading(context);
    final short = d.h < 510, compact = d.w < 660;
    final slim =
        short ||
        d.h < 620 ||
        settings?.enabled('compactPlayer', fallback: false) == true;
    final margin = short
        ? 22.0
        : compact
        ? 24.0
        : (d.w * .052).clamp(24.0, 100.0);
    final upper = ((short ? 52 : 72) / d.h).clamp(.04, .2);
    final portrait = d.readerChrome && !d.short;
    final paper = PageTone.of(r).palette(context).background;
    final background = portrait && PageTone.of(r) == PageTone.night
        ? paper
        : Tones.of(context).canvas;
    final docked =
        d.short ||
        !d.couch &&
            (!short || d.w >= 650) &&
            (portrait || MediaQuery.textScalerOf(context).scale(1) <= 1.25) &&
            d.w >= 360;
    final tint = d.short ? ink : Colors.white;
    final dockInset = docked && d.w < 380 ? 12.0 : margin;
    ReadingDock actions([Widget? progress]) => ReadingDock(
      r,
      progress: progress,
      contents: () => open(contents),
      display: docked
          ? (_) => open(() => ReadingTools(session, book, r).display(context))
          : null,
      xray: !session.reader.canAsk
          ? null
          : () => open(() => ReadingTools(session, book, r).xray(context)),
      ask: ask == null ? null : () => open(ask!),
      talk: talk == null ? null : () => open(talk!),
      close: hide,
      initiallyChoosing: showModes,
    );
    final top = pageHeadingHeight(context);
    final (fadeDepth, solidDepth) = switch (d) {
      _ when d.narrow => (278, 172),
      _ when d.compactTablet => (230, 120),
      _ => (355, 207),
    };
    final fade = (1 - fadeDepth / d.h).clamp(.36, .67);
    final solid = (1 - solidDepth / d.h).clamp(.60, .83);
    final timelineWidth = pageTimelineWidth(context);
    Widget timeline(VoidCallback toggle, VoidCallback hideInfo) =>
        ConstrainedBox(
          constraints: BoxConstraints(maxWidth: timelineWidth),
          child: TapRegion(
            groupId: r,
            child: PageTimeline(
              r,
              foreground: tint,
              docked: d.short,
              showLabel: progress,
              toggleInfo: toggle,
              hideInfo: hideInfo,
            ),
          ),
        );
    final panel = Padding(
      padding: EdgeInsets.fromLTRB(
        dockInset,
        0,
        dockInset,
        d.wideBrowser
            ? 26
            : d.narrow && !short
            ? 18
            : short
            ? 8
            : portrait &&
                  docked &&
                  (d.panelLayout ||
                      MediaQuery.viewPaddingOf(context).bottom > 0)
            ? 6
            : compact
            ? 16
            : (d.h * .055).clamp(8.0, 62.0),
      ),
      child: GestureDetector(
        onVerticalDragEnd: (v) {
          if ((v.primaryVelocity ?? 0) > 125) hide();
        },
        child: SingleChildScrollView(
          primary: false,
          child: ProgressControls(
            r,
            (toggle, hideInfo) => Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (!docked)
                  Row(
                    children: [
                      Expanded(
                        child: PageHeading(session, book, r, quiet: false),
                      ),
                      display(),
                    ],
                  ),
                if (d.short)
                  actions(
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 12),
                      child: timeline(toggle, hideInfo),
                    ),
                  )
                else ...[
                  timeline(toggle, hideInfo),
                  gap(
                    slim
                        ? 4
                        : portrait
                        ? 0
                        : 10,
                  ),
                  actions(),
                ],
              ],
            ),
          ),
        ),
      ),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        QuietPage(
          session,
          book,
          r,
          expanded: expanded,
          back: back,
          about: about,
          display: () =>
              open(() => ReadingTools(session, book, r).display(context)),
          switchModes: switchModes,
          extra: [
            if (!d.mobile) ...[
              pageButton(
                words.clientFindInBook,
                PageIcon.search,
                find,
                tint: ink,
              ),
              pageButton(
                words.readerContents,
                PageIcon.list,
                contents,
                tint: ink,
              ),
              BookmarkButton(places, r, quiet: true),
            ],
          ],
          child: GestureDetector(
            excludeFromSemantics: true,
            behavior: HitTestBehavior.opaque,
            onTapUp: (e) {
              final x = e.globalPosition.dx / d.w;
              if (r.look.paged && (x < .22 || x > .78)) {
                r.turnPage?.call(x > .78);
              } else {
                reveal();
              }
            },
            child: child,
          ),
        ),
        if (expanded)
          _RevealControls(
            tones: d.short
                ? pageControlsTone(context, paper)
                : Tones.of(context),
            child: Stack(
              fit: StackFit.expand,
              children: [
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  excludeFromSemantics: true,
                  onTap: hide,
                  onVerticalDragEnd: d.mobile
                      ? null
                      : (v) {
                          if ((v.primaryVelocity ?? 0) > 125) hide();
                        },
                  child: d.short
                      ? null
                      : BesideGlass(
                          DecoratedBox(
                            decoration: BoxDecoration(
                              gradient: LinearGradient(
                                begin: Alignment.topCenter,
                                end: Alignment.bottomCenter,
                                colors: [
                                  background,
                                  background.withValues(alpha: .95),
                                  background.withValues(alpha: 0),
                                  background.withValues(alpha: 0),
                                  background.withValues(
                                    alpha: portrait ? 1 : .97,
                                  ),
                                  background,
                                ],
                                stops: [
                                  0,
                                  docked ? upper * .55 : upper,
                                  docked ? upper : upper * 1.6,
                                  docked
                                      ? portrait
                                            ? fade
                                            : .67
                                      : .44,
                                  docked
                                      ? portrait
                                            ? solid
                                            : .88
                                      : compact && !slim
                                      ? 0.68
                                      : 0.76,
                                  1,
                                ],
                              ),
                            ),
                          ),
                        ),
                ),
                if (d.readerChrome && r.look.paged)
                  PageSwipe(
                    width: d.w,
                    turn: (next) {
                      hide();
                      r.turnPage?.call(next);
                    },
                  ),
                Align(
                  alignment: Alignment.topCenter,
                  child: Padding(
                    padding: EdgeInsets.symmetric(
                      horizontal: d.narrow
                          ? d.inset
                          : compact
                          ? 12
                          : margin - 10,
                      vertical: d.narrow && !short
                          ? 16
                          : d.wideBrowser
                          ? 20
                          : d.panelLayout
                          ? 9
                          : anchored
                          ? (top - 44) / 2
                          : compact || short
                          ? 8
                          : 20,
                    ),
                    child: Row(
                      children: [
                        if (docked) ...[
                          GlassSurface(
                            child: pageButton(
                              words.clientCloseBook,
                              PageIcon.chevronLeft,
                              back,
                              tint: tint,
                            ),
                          ),
                          SizedBox(
                            width: d.readerChrome && question == null ? 62 : 10,
                          ),
                          Expanded(
                            child:
                                question ??
                                (d.short
                                    ? Center(
                                        heightFactor: 1,
                                        child: PageTitle(book.title),
                                      )
                                    : text(
                                        book.title,
                                        16,
                                        lines: 1,
                                        bold: true,
                                        align: TextAlign.center,
                                        phone: PhoneText.body,
                                      )),
                          ),
                          gap(10),
                          GlassSurface(child: BookmarkButton(places, r)),
                          gap(8),
                          Builder(
                            builder: (anchor) => GlassSurface(
                              child: pageButton(
                                words.readerChromeMore,
                                PageIcon.ellipsis,
                                () => more(context, anchor, hasBookmark: true),
                                tint: tint,
                              ),
                            ),
                          ),
                        ] else ...[
                          pageButton(
                            words.clientCloseBook,
                            PageIcon.chevronLeft,
                            back,
                          ),
                          Expanded(child: question ?? const SizedBox.shrink()),
                          Builder(
                            builder: (anchor) => pageButton(
                              words.readerChromeMore,
                              PageIcon.ellipsis,
                              () => more(context, anchor),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
                Padding(
                  padding: EdgeInsets.only(top: compact || short ? 65 : 88),
                  child: Align(
                    alignment: Alignment.bottomCenter,
                    child: FloatingControls(child: panel),
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}

class _RevealControls extends StatefulWidget {
  const _RevealControls({required this.child, required this.tones});
  final Tones tones;
  final Widget child;
  @override
  State<_RevealControls> createState() => _RevealControlsState();
}

class _RevealControlsState extends State<_RevealControls>
    with SingleTickerProviderStateMixin {
  late final AnimationController animation;
  @override
  void initState() {
    super.initState();
    animation = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 200),
    )..forward();
  }

  @override
  Widget build(BuildContext context) => ToneScope(
    widget.tones,
    child: MediaQuery.disableAnimationsOf(context)
        ? widget.child
        : FadedGlass.over(
            animation.drive(CurveTween(curve: Curves.easeOutCubic)),
            RepaintBoundary(child: widget.child),
          ),
  );
  @override
  void dispose() {
    animation.dispose();
    super.dispose();
  }
}
