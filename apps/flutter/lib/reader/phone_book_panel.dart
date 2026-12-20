import 'package:flutter/material.dart';

import '../data/discovery.dart';
import '../kit.dart';
import '../ui/reader_segments.dart';
import '../ui/wp_glyph.dart';
import 'book_overview.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';

Future<T?> showBookPanel<T>(BuildContext context, Widget panel) =>
    showModalBottomSheet<T>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      backgroundColor: Colors.transparent,
      barrierColor: AccessScope.opaque(context)
          ? Tones.of(context).canvas.withValues(alpha: .94)
          : const Color(0x56000000),
      elevation: 0,
      showDragHandle: false,
      constraints: readingSheetConstraints(context),
      sheetAnimationStyle: AnimationStyle(
        duration: motion(context, 335),
        reverseDuration: motion(context, 255),
      ),
      builder: (_) => panel,
    );

class PhoneBookPanel extends StatefulWidget {
  const PhoneBookPanel(
    this.session,
    this.initial,
    this.view,
    this.body, {
    super.key,
  });
  final LibrarySession session;
  final int initial;
  final Future<Details> Function() view;
  final Widget Function(BuildContext, Details, int) body;

  @override
  State<PhoneBookPanel> createState() => _Panel();
}

class _Panel extends State<PhoneBookPanel> {
  late int tab = widget.initial;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final short = MediaQuery.sizeOf(context).height < 540;
    final gutter = (MediaQuery.sizeOf(context).width * .05).clamp(16.0, 32.0);
    return DraggableScrollableSheet(
      expand: false,
      snap: true,
      minChildSize: short ? .75 : .45,
      initialChildSize: 1,
      builder: (context, scroll) => Material(
        color: tones.raised,
        borderRadius: const BorderRadius.vertical(top: Radius.circular(32)),
        clipBehavior: Clip.antiAlias,
        child: Column(
          children: [
            Container(
              margin: const EdgeInsets.only(top: 7),
              width: 36,
              height: 5,
              decoration: pane(fill: tones.ink.withValues(alpha: .28)),
            ),
            Expanded(
              child: ListenableBuilder(
                listenable: widget.session,
                builder: (context, _) => Stack(
                  fit: StackFit.expand,
                  children: [
                    Pending(widget.view(), (v) {
                      final book = v.book;
                      return Column(
                        children: [
                          Padding(
                            padding: EdgeInsets.fromLTRB(
                              68,
                              7,
                              68,
                              short ? 6 : 13,
                            ),
                            child: ConstrainedBox(
                              constraints: const BoxConstraints(minHeight: 50),
                              child: Center(
                                child: Column(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Semantics(
                                      header: true,
                                      child: text(
                                        book.title,
                                        18,
                                        bold: true,
                                        tracking: -.35,
                                        lines: short ? 1 : 2,
                                        height: 1.12,
                                        align: TextAlign.center,
                                      ),
                                    ),
                                    if (!short && book.author != null) ...[
                                      gap(2),
                                      text(
                                        book.author!,
                                        15,
                                        lines: 1,
                                        color: muted,
                                      ),
                                    ],
                                  ],
                                ),
                              ),
                            ),
                          ),
                          Padding(
                            padding: EdgeInsets.symmetric(horizontal: gutter),
                            child: ReaderSegments<int>(
                              values: {
                                1: w.notesKindNotes,
                                2: w.libraryDetails,
                              },
                              selected: tab,
                              choose: (value) => setState(() => tab = value),
                            ),
                          ),
                          Expanded(
                            child: ListView(
                              key: PageStorageKey((book.id, tab)),
                              controller: scroll,
                              padding: EdgeInsets.fromLTRB(
                                gutter,
                                22,
                                gutter,
                                MediaQuery.paddingOf(context).bottom + 28,
                              ),
                              children: [
                                TweenAnimationBuilder<double>(
                                  tween: Tween(begin: 0, end: 1),
                                  duration: motion(context, 210),
                                  curve: curve,
                                  builder: (_, progress, child) =>
                                      Transform.translate(
                                        offset: Offset(0, (1 - progress) * 10),
                                        child: child,
                                      ),
                                  child: Column(
                                    crossAxisAlignment:
                                        CrossAxisAlignment.stretch,
                                    children: [
                                      if (tab == 2 && book.percent > 0) ...[
                                        BookProgress(v),
                                        gap(20),
                                      ],
                                      widget.body(context, v, tab),
                                    ],
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ],
                      );
                    }),
                    PositionedDirectional(
                      top: 9,
                      end: 14,
                      child: circle(
                        w.libraryBookChapters,
                        Icons.close,
                        () => Navigator.maybePop(context),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class PhoneBookTools extends StatelessWidget {
  const PhoneBookTools(this.menu, this.info, {super.key});
  final VoidCallback menu, info;

  @override
  Widget build(BuildContext context) => GlassSurface(
    overArtwork: true,
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final (name, icon, tap) in [
          (context.words.libraryDetails, Icons.info_outline, info),
          (context.words.clientBookActions, Icons.more_horiz, menu),
        ])
          Press(
            name,
            tap,
            SizedBox(
              width: 56,
              height: 44,
              child: Center(child: WpGlyph(icon, size: 24)),
            ),
            grow: false,
          ),
      ],
    ),
  );
}
