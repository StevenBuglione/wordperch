import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'menu_hold.dart';
import 'menu_item.dart';
import 'menu_look.dart';
import 'menu_mark.dart';
import 'text_ruler.dart';
import 'typography.dart';
import 'whole_words.dart';
import 'wp_symbol.dart';

class MenuRows<T> extends StatelessWidget {
  const MenuRows(
    this.items, {
    required this.choose,
    this.top = const [],
    this.inside,
    this.back,
    this.enter,
    this.turned,
    this.heading,
    this.atChosen = false,
    super.key,
  });
  final List<GlassMenuItem<T>?> items;
  final List<GlassMenuItem<T>> top;
  final ValueChanged<GlassMenuItem<T>> choose;
  final GlassMenuItem<T>? inside;
  final VoidCallback? back;
  final void Function(GlassMenuItem<T> item, BuildContext row)? enter;
  final Animation<double>? turned;
  final String? heading;
  final bool atChosen;

  @override
  Widget build(BuildContext context) {
    final look = MenuLook.of(context);
    final parent = inside;
    final tiles = parent == null && !look.large ? top : const <Never>[];
    final rows = _apart([
      if (parent == null && look.large && top.isNotEmpty) ...[...top, null],
      ...items,
    ]);
    assert(_alike(rows), 'Give every row of a menu an icon, or none');
    assert(_redLast(rows), 'Put the red rows of a menu last');
    return MenuHold(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (parent != null) ...[
            MenuChoice(
              MaterialLocalizations.of(context).backButtonTooltip,
              back!,
              slides: false,
              child: _Line(
                look,
                parent.label,
                icon: parent.icon,
                symbol: parent.symbol,
                bold: true,
                opens: true,
                turned: turned,
              ),
            ),
            _Rule(look),
          ] else if (heading case final title?)
            _Heading(look, title),
          if (tiles.isNotEmpty) ...[
            Row(
              children: [
                for (final item in tiles) Expanded(child: _tile(look, item)),
              ],
            ),
            _Rule(look),
          ],
          ?parent?.body,
          for (final item in rows)
            if (item == null)
              _Rule(look)
            else if (atChosen && (item.checked ?? false))
              _InView(_row(look, item))
            else
              _row(look, item),
        ],
      ),
    );
  }

  static bool _marked(GlassMenuItem<Object?> item) =>
      item.icon != null || item.symbol != null;

  static bool _alike(List<GlassMenuItem<Object?>?> rows) =>
      {for (final row in rows.nonNulls) _marked(row)}.length < 2;

  static bool _redLast(List<GlassMenuItem<Object?>?> rows) => rows.nonNulls
      .skipWhile((row) => !row.destructive)
      .every((row) => row.destructive);

  List<GlassMenuItem<T>?> _apart(List<GlassMenuItem<T>?> rows) {
    final first = rows.indexWhere((row) => row?.destructive ?? false);
    return first < 1 || rows[first - 1] == null
        ? rows
        : [...rows.take(first), null, ...rows.skip(first)];
  }

  Widget _row(MenuLook look, GlassMenuItem<T> item) => Semantics(
    checked: item.checked,
    child: item.answer == MenuAnswer.ready
        ? _choice(look, item)
        : Semantics(
            button: true,
            enabled: false,
            label: item.label,
            excludeSemantics: true,
            child: _line(look, item),
          ),
  );

  Widget _choice(MenuLook look, GlassMenuItem<T> item) => Builder(
    builder: (row) => MenuChoice(
      [item.label, ?item.detail].join(', '),
      () => switch (enter) {
        final enter? when item.submenu != null => enter(item, row),
        _ => choose(item),
      },
      rests: switch (enter) {
        final enter? when item.submenu != null => () => enter(item, row),
        _ => null,
      },
      child: _line(look, item),
    ),
  );

  Widget _line(MenuLook look, GlassMenuItem<T> item) => _Line(
    look,
    item.label,
    icon: item.icon,
    symbol: item.symbol,
    detail: item.detail,
    red: item.destructive,
    awaited: item.answer == MenuAnswer.awaited,
    room: item.room,
    lines: item.lines,
    ticked: item.checked ?? false,
    opens: item.submenu != null,
  );

  Widget _tile(MenuLook look, GlassMenuItem<T> item) => MenuChoice(
    item.label,
    () => choose(item),
    child: ConstrainedBox(
      constraints: const BoxConstraints(minHeight: MenuLook.tiles),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(2, 5, 2, 6),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            MenuMark(
              item.icon,
              symbol: item.symbol,
              size: MenuLook.tile * look.marks,
              color: look.ink,
            ),
            const SizedBox(height: 4),
            text(item.label, MenuLook.small, lines: 1, align: TextAlign.center),
          ],
        ),
      ),
    ),
  );
}

class _InView extends StatefulWidget {
  const _InView(this.child);
  final Widget child;

  @override
  State<_InView> createState() => _InViewState();
}

class _InViewState extends State<_InView> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(Scrollable.ensureVisible(context, alignment: .5));
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class _Line extends StatelessWidget {
  const _Line(
    this.look,
    this.label, {
    this.icon,
    this.symbol,
    this.detail,
    this.bold = false,
    this.red = false,
    this.ticked = false,
    this.opens = false,
    this.awaited = false,
    this.room = const [],
    this.lines,
    this.turned,
  });
  final Animation<double>? turned;
  final MenuLook look;
  final String label;
  final IconData? icon;
  final WpSymbol? symbol;
  final String? detail;
  final bool bold, red, ticked, opens, awaited;
  final List<String> room;
  final int? lines;

  @override
  Widget build(BuildContext context) {
    final ink = awaited
        ? look.awaited
        : red
        ? look.danger(context)
        : look.ink;
    final quiet = look.quiet;
    final side = look.marks;
    final words = look.large
        ? LayoutBuilder(
            builder: (_, box) => WholeWords(
              label,
              MenuLook.words,
              room: box.maxWidth,
              weight: bold ? FontWeight.w600 : null,
              tracking: -.25,
              color: ink,
              lines: lines,
            ),
          )
        : text(
            label,
            MenuLook.words,
            tracking: -.25,
            bold: bold,
            color: ink,
            lines: lines,
          );
    final value = switch (detail) {
      final shown? => text(shown, MenuLook.value, color: quiet),
      null => null,
    };
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: MenuLook.row),
      child: Padding(
        padding: EdgeInsetsDirectional.only(
          top: 9,
          bottom: 9,
          end: opens ? MenuLook.arrowEnd : MenuLook.end,
        ),
        child: Row(
          children: [
            if (icon != null || symbol != null)
              Padding(
                padding: EdgeInsetsDirectional.only(
                  start: MenuLook.markStart * side,
                ),
                child: SizedBox(
                  width: MenuLook.markRoom * side,
                  child: Center(
                    heightFactor: 1,
                    child: MenuMark(
                      icon,
                      symbol: symbol,
                      size: MenuLook.mark * side,
                      color: ink,
                    ),
                  ),
                ),
              )
            else
              const SizedBox(width: MenuLook.bare),
            Expanded(
              child: room.isNotEmpty
                  ? _Room(look, room, child: words)
                  : value == null || !look.large
                  ? words
                  : Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [words, value],
                    ),
            ),
            if (value != null && !look.large)
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 10),
                child: value,
              ),
            if (opens || ticked)
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 6),
                child: _Turning(
                  turned,
                  child: MenuMark(
                    ticked ? Icons.check : Icons.chevron_right,
                    size: (ticked ? MenuLook.tick : MenuLook.arrow) * side,
                    color: opens ? ink : quiet,
                    strong: opens,
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Room extends StatelessWidget {
  const _Room(this.look, this.labels, {required this.child});
  final MenuLook look;
  final List<String> labels;
  final Widget child;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final ruler = TextRuler(context);
      final tallest = labels
          .map(
            (label) => ruler.height(
              label,
              MenuLook.words,
              room: box.maxWidth,
              tracking: -.25,
              height: look.large ? 1.2 : 1.26,
              whole: look.large,
            ),
          )
          .reduce(math.max);
      ruler.dispose();
      return ConstrainedBox(
        constraints: BoxConstraints(minHeight: tallest),
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          heightFactor: 1,
          child: child,
        ),
      );
    },
  );
}

class _Turning extends StatelessWidget {
  const _Turning(this.by, {required this.child});
  final Animation<double>? by;
  final Widget child;

  @override
  Widget build(BuildContext context) => switch (by) {
    final by? => RotationTransition(
      turns: by.drive(
        Tween(
          begin: 0,
          end: Directionality.of(context) == TextDirection.rtl ? -.25 : .25,
        ),
      ),
      child: child,
    ),
    null => child,
  };
}

class _Rule extends StatelessWidget {
  const _Rule(this.look);
  final MenuLook look;

  @override
  Widget build(BuildContext context) => Divider(
    height: MenuLook.gap,
    indent: MenuLook.rule,
    endIndent: MenuLook.rule,
    color: look.line,
  );
}

class _Heading extends StatelessWidget {
  const _Heading(this.look, this.title);
  final MenuLook look;
  final String title;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(
      MenuLook.bare,
      6,
      MenuLook.end,
      4,
    ),
    child: Semantics(
      header: true,
      child: text(
        title,
        MenuLook.small,
        weight: FontWeight.w600,
        color: look.quiet,
      ),
    ),
  );
}
