import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';

typedef OrderEntry = ({String id, String name, CatalogBook? book});

enum _Move { up, down, top, end }

class OrderRows extends StatefulWidget {
  const OrderRows(
    this.session,
    this.rows,
    this.save, {
    required this.remove,
    super.key,
  });
  final LibrarySession session;
  final List<OrderEntry> rows;
  final Future<void> Function(List<OrderEntry> next) save;
  final void Function(OrderEntry entry) remove;

  @override
  State<OrderRows> createState() => _OrderRowsState();
}

class _OrderRowsState extends State<OrderRows> {
  static const _corner = Radius.circular(26);
  List<OrderEntry>? moved;
  List<OrderEntry> get rows => moved ?? widget.rows;

  Future<void> _to(int from, int to) async {
    if (moved != null || from == to || to < 0 || to >= rows.length) return;
    final next = rows.toList();
    next.insert(to, next.removeAt(from));
    setState(() => moved = next);
    await widget.save(next);
    if (mounted) setState(() => moved = null);
  }

  Future<void> _menu(BuildContext anchor, int at) async {
    final w = context.words;
    final last = rows.length - 1;
    final chosen = await showGlassMenu<_Move>(
      anchor,
      dismiss: w.commonClose,
      items: [
        if (at > 0) GlassMenuItem(_Move.up, w.pagesMoveUp, Icons.arrow_upward),
        if (at < last)
          GlassMenuItem(_Move.down, w.pagesMoveDown, Icons.arrow_downward),
        if (at > 1)
          GlassMenuItem(_Move.top, w.pagesMoveTop, Icons.vertical_align_top),
        if (at < last - 1)
          GlassMenuItem(_Move.end, w.pagesMoveEnd, Icons.vertical_align_bottom),
      ],
    );
    if (!mounted || chosen == null) return;
    await _to(at, switch (chosen) {
      _Move.up => at - 1,
      _Move.down => at + 1,
      _Move.top => 0,
      _Move.end => last,
    });
  }

  @override
  Widget build(BuildContext context) => CustomScrollView(
    slivers: [
      SliverPadding(
        padding: accountInsets(context) + HeadingRoom.inset(context),
        sliver: DecoratedSliver(
          decoration: ShapeDecoration(
            color: preferenceSurface(context),
            shape: const RoundedSuperellipseBorder(
              borderRadius: BorderRadius.all(_corner),
            ),
          ),
          sliver: SliverReorderableList(
            itemCount: rows.length,
            itemBuilder: _row,
            onReorderStart: (_) => Haptics.press(),
            onReorderItem: (from, to) => unawaited(_to(from, to)),
            onReorderEnd: (_) => Haptics.selection(),
            proxyDecorator: _lifted,
          ),
        ),
      ),
    ],
  );

  Widget _lifted(Widget child, int _, Animation<double> _) => Material(
    color: preferenceSurface(context, elevated: true),
    elevation: 6,
    borderRadius: BorderRadius.circular(14),
    child: child,
  );

  Widget _row(BuildContext context, int i) {
    final entry = rows[i];
    final book = entry.book;
    final w = context.words;
    return ReorderableDelayedDragStartListener(
      key: ValueKey(entry.id),
      index: i,
      child: Material(
        type: MaterialType.transparency,
        child: Semantics(
          customSemanticsActions: {
            if (i > 0)
              CustomSemanticsAction(label: w.pagesMoveUp): () =>
                  unawaited(_to(i, i - 1)),
            if (i < rows.length - 1)
              CustomSemanticsAction(label: w.pagesMoveDown): () =>
                  unawaited(_to(i, i + 1)),
          },
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (i > 0) _rule(context, book != null),
              PhoneRow(
                entry.name,
                subtitle: book?.author,
                leading: book == null
                    ? null
                    : SizedBox(
                        width: _cover,
                        child: BookCover(widget.session, book, 60),
                      ),
                trailing: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (book != null)
                      IconButton(
                        tooltip: w.adminRemoveNamed(entry.name),
                        onPressed: () => widget.remove(entry),
                        icon: WpGlyph(
                          Icons.close,
                          size: 20,
                          color: Tones.of(context).secondary,
                        ),
                      ),
                    if (rows.length > 1) _handle(context, i),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  static const _cover = 44.0;

  Widget _handle(BuildContext context, int i) => ReorderableDragStartListener(
    index: i,
    child: Builder(
      builder: (anchor) => Press(
        context.words.libraryArrangeMove(rows[i].name),
        () => unawaited(_menu(anchor, i)),
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(20, 11, 2, 11),
          child: WpGlyph(
            Icons.drag_indicator,
            size: 22,
            color: Tones.of(context).secondary,
          ),
        ),
        grow: false,
        menu: true,
        radius: 12,
      ),
    ),
  );

  Widget _rule(BuildContext context, bool covered) {
    final tone = Tones.of(context);
    final contrast = tone == Tones.contrast;
    return Padding(
      padding: EdgeInsetsDirectional.only(
        start: covered ? 20 + _cover + 14 : 20,
        end: 18,
      ),
      child: SizedBox(
        height: contrast ? 1 : .6,
        child: ColoredBox(
          color: tone.ink.withValues(alpha: contrast ? .55 : .135),
        ),
      ),
    );
  }
}
