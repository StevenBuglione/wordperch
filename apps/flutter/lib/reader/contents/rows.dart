import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/lifted_menu.dart';
import '../../ui/swipe_row.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

const contentsInset = 14.0;

class ContentsLine extends StatelessWidget {
  const ContentsLine({super.key});

  @override
  Widget build(BuildContext context) => Divider(
    height: 1,
    thickness: .5,
    indent: contentsInset,
    endIndent: contentsInset,
    color: Tones.of(context).ink.withValues(alpha: .13),
  );
}

class ContentsNumber extends StatelessWidget {
  const ContentsNumber(this.value, {super.key});
  final String value;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.only(start: 14),
    child: Text(
      value,
      maxLines: 1,
      style: type(
        15,
        color: Tones.of(context).secondary,
      ).copyWith(fontFeatures: const [FontFeature.tabularFigures()]),
    ),
  );
}

typedef ChapterReview = ({Future<bool> Function() found, VoidCallback open});

class ChapterRow extends StatefulWidget {
  const ChapterRow(
    this.title,
    this.value,
    this.open, {
    required this.ground,
    this.marksDone = false,
    this.read,
    this.listen,
    required this.current,
    required this.done,
    this.review,
    this.depth = 0,
    super.key,
  });
  final ChapterReview? review;
  final String title;
  final String? value;
  final VoidCallback open;
  final VoidCallback? read, listen;
  final Color ground;
  final bool current, done, marksDone;
  final int depth;

  @override
  State<ChapterRow> createState() => _ChapterRowState();
}

class _ChapterRowState extends State<ChapterRow> {
  static const _held = Duration(milliseconds: 100);
  Timer? _asks;
  bool _empty = false;

  @override
  void dispose() {
    _asks?.cancel();
    super.dispose();
  }

  void _touched() {
    final review = widget.review;
    if (review == null) return;
    _asks?.cancel();
    _asks = Timer(_held, () async {
      final found = await review.found();
      if (mounted && found == _empty) setState(() => _empty = !found);
    });
  }

  Future<void> _menu(BuildContext context) async {
    final w = context.words;
    final ChapterRow(:read, :listen, :ground) = widget;
    final review = _empty ? null : widget.review;
    final chosen = await showLiftedMenu<VoidCallback>(
      context,
      dismiss: w.commonClose,
      lifted: _face(context),
      ground: ground,
      room: const EdgeInsets.symmetric(horizontal: 2),
      items: [
        if (read != null)
          GlassMenuItem(read, w.readerHoldRead, Icons.menu_book_outlined),
        if (listen != null)
          GlassMenuItem(listen, w.readerHoldListen, Icons.headphones),
        if (review != null)
          GlassMenuItem(review.open, w.readerChapterLookBack, Icons.history),
      ],
    );
    if (context.mounted) chosen?.call();
  }

  Widget _face(BuildContext context) => Container(
    constraints: const BoxConstraints(minHeight: 48),
    padding: EdgeInsetsDirectional.fromSTEB(
      contentsInset + 18 * widget.depth,
      11,
      contentsInset,
      11,
    ),
    decoration: widget.current
        ? ShapeDecoration(
            color: Tones.of(context).ink.withValues(alpha: .1),
            shape: RoundedSuperellipseBorder(
              borderRadius: BorderRadius.circular(UiCorner.card),
            ),
          )
        : null,
    child: Row(
      children: [
        Expanded(
          child: text(
            widget.title,
            17,
            tracking: -.25,
            lines: 2,
            weight: widget.current ? FontWeight.w600 : FontWeight.w400,
          ),
        ),
        if (widget.marksDone && widget.done)
          Padding(
            padding: const EdgeInsetsDirectional.only(start: 14),
            child: WpGlyph(
              Icons.check,
              size: 17,
              color: Tones.of(context).secondary,
            ),
          ),
        if (widget.value case final shown?) ContentsNumber(shown),
      ],
    ),
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final ChapterRow(:title, :value, :open, :current, :done) = widget;
    return Semantics(
      selected: current,
      customSemanticsActions: {
        CustomSemanticsAction(label: w.readerHoldRead): ?widget.read,
        CustomSemanticsAction(label: w.readerHoldListen): ?widget.listen,
        if (widget.review case final review? when !_empty)
          CustomSemanticsAction(label: w.readerChapterLookBack): review.open,
      },
      child: Listener(
        onPointerDown: (_) => _touched(),
        onPointerUp: (_) => _asks?.cancel(),
        onPointerCancel: (_) => _asks?.cancel(),
        child: Press(
          [
            title,
            if (current) w.clientCurrentChapter,
            if (done) w.libraryBookCompleted,
            ?value,
          ].join(', '),
          open,
          _face(context),
          onLongPress: widget.read == null && widget.listen == null
              ? null
              : () => unawaited(_menu(context)),
          radius: UiCorner.card,
          grow: false,
        ),
      ),
    );
  }
}

typedef PlaceEntry = ({
  Object id,
  String quote,
  String? note,
  String chapter,
  String? page,
  bool marked,
  VoidCallback? open,
  VoidCallback? write,
  VoidCallback remove,
});

class PlaceRow extends StatelessWidget {
  const PlaceRow(this.entry, this.opened, this.ground, {super.key});
  final Color ground;
  final PlaceEntry entry;
  final ValueNotifier<Object?> opened;

  Future<void> _menu(BuildContext context) async {
    final w = context.words;
    final chosen = await showLiftedMenu<VoidCallback>(
      context,
      dismiss: w.commonClose,
      lifted: _face(context),
      ground: ground,
      room: const EdgeInsets.symmetric(horizontal: 2),
      items: [
        GlassMenuItem(
          () => unawaited(Clipboard.setData(ClipboardData(text: entry.quote))),
          w.settingsCopy,
          Icons.copy_outlined,
        ),
        if (entry.write case final write?)
          GlassMenuItem(
            write,
            entry.note == null ? w.clientAddNote : w.notesEditNote,
            Icons.edit_outlined,
          ),
        null,
        GlassMenuItem(
          entry.remove,
          w.settingsDelete,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
    );
    if (context.mounted) chosen?.call();
  }

  Widget _face(BuildContext context) {
    final tone = Tones.of(context);
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          entry.quote,
          17,
          book: true,
          lines: 3,
          height: 1.32,
          color: tone.ink.withValues(alpha: entry.open == null ? .6 : 1),
        ),
        if (entry.note case final note?) ...[
          gap(5),
          text(note, 15, lines: 2, color: tone.secondary),
        ],
        gap(6),
        text(entry.chapter, 13, lines: 1, color: tone.secondary),
      ],
    );
    return Padding(
      padding: const EdgeInsets.symmetric(
        horizontal: contentsInset,
        vertical: 13,
      ),
      child: IntrinsicHeight(
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (entry.marked)
              Container(
                width: 3,
                margin: const EdgeInsetsDirectional.only(end: 12),
                decoration: BoxDecoration(
                  color: const Color(0xffe2b33c),
                  borderRadius: BorderRadius.circular(2),
                ),
              ),
            Expanded(child: words),
            if (entry.page case final page?)
              Align(
                alignment: AlignmentDirectional.topEnd,
                child: ContentsNumber(page),
              ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => SwipeRow(
    opened: opened,
    tucked: true,
    actions: [
      (
        label: context.words.settingsDelete,
        icon: Icons.delete_outline,
        color: const Color(0xffff3b30),
        run: entry.remove,
      ),
    ],
    child: Builder(
      builder: (row) => Press(
        [entry.quote, ?entry.note, entry.chapter, ?entry.page].join(', '),
        entry.open ?? () => unawaited(_menu(row)),
        _face(row),
        onLongPress: () => unawaited(_menu(row)),
        radius: UiCorner.card,
        grow: false,
      ),
    ),
  );
}

class ContentsEmpty extends StatelessWidget {
  const ContentsEmpty(this.icon, this.title, this.hint, {super.key});
  final IconData icon;
  final String title, hint;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(36, 24, 36, 72),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          WpGlyph(icon, size: 40, color: tone.secondary),
          gap(14),
          text(title, 20, bold: true, tracking: -.45, align: TextAlign.center),
          gap(6),
          ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: MediaQuery.textScalerOf(context).scale(250),
            ),
            child: text(
              hint,
              15,
              color: tone.secondary,
              align: TextAlign.center,
            ),
          ),
        ],
      ),
    );
  }
}
