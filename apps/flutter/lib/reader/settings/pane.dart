import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';

double settingsColumn(BuildContext context, double other) =>
    displayOf(context).roomy ? 792 : other;

abstract interface class BroadSettings {
  bool get broad;
}

class SettingsPane extends InheritedWidget {
  const SettingsPane({
    required this.clock,
    required this.beside,
    required this.top,
    required this.width,
    required super.child,
    super.key,
  });
  final double clock, width;
  final bool beside;
  final Route<dynamic>? top;

  static SettingsPane? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<SettingsPane>();

  static bool holds(BuildContext context) =>
      of(context) != null && displayOf(context).roomy;

  static bool startsAt(BuildContext context) {
    final pane = of(context), route = ModalRoute.of(context);
    if (pane == null || route == null) return false;
    return route.isFirst || pane.beside && route == pane.top;
  }

  @override
  bool updateShouldNotify(SettingsPane old) =>
      old.clock != clock ||
      old.beside != beside ||
      old.top != top ||
      old.width != width;
}

class SettingsForm extends InheritedWidget {
  const SettingsForm({required super.child, super.key});

  static bool holds(BuildContext context) =>
      context.getInheritedWidgetOfExactType<SettingsForm>() != null;

  @override
  bool updateShouldNotify(SettingsForm old) => false;
}

class PanePlace extends StatelessWidget {
  const PanePlace(this.page, {super.key});
  final Widget page;

  static const edge = 16.0;
  static const _column = 720.0, _broad = 1080.0;

  static double side(double width) => math.max(
    width >= 1000
        ? 56
        : width >= 700
        ? 44
        : 24,
    (width - _broad) / 2,
  );

  static EdgeInsets around(
    BuildContext context,
    SettingsPane pane,
    double width,
  ) {
    final start = displayOf(context).roomy ? side(pane.width) - edge : 0.0;
    return EdgeInsetsDirectional.only(
      start: start,
      end: math.max(0, pane.width - start - width),
      top: pane.clock,
    ).resolve(Directionality.of(context));
  }

  @override
  Widget build(BuildContext context) {
    final pane = SettingsPane.of(context);
    if (pane == null || !displayOf(context).roomy) return page;
    final broad = switch (page) {
      final BroadSettings page => page.broad,
      _ => false,
    };
    final letters = MediaQuery.textScalerOf(context).scale(17) / 17;
    final side = PanePlace.side(pane.width);
    final free = pane.width - 2 * side;
    final own = broad ? free : math.min(free, _column * letters.clamp(1, 1.4));
    final around = MediaQuery.of(context);
    return Padding(
      padding: EdgeInsetsDirectional.only(
        start: side - edge,
        end: pane.width - side - own - edge,
      ),
      child: MediaQuery(
        data: around.copyWith(
          size: Size(math.max(600, own + 2 * edge), around.size.height),
        ),
        child: page,
      ),
    );
  }
}

class PaneColumns extends StatelessWidget {
  const PaneColumns(
    this.first,
    this.second, {
    this.shares = (1, 1),
    this.apart = 24,
    this.untitled = (false, false),
    super.key,
  });
  final List<Widget> first, second;
  final (bool, bool) untitled;
  final (int, int) shares;
  final double apart;

  static const _least = 330.0;

  static double titleRoom(BuildContext context) =>
      MediaQuery.textScalerOf(context).scale(15) * 1.3 + 8;

  static bool fit(BuildContext context, double width) =>
      width >=
      2 * _least * (MediaQuery.textScalerOf(context).scale(17) / 17) + 24;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      Widget column(List<Widget> parts, {bool lower = false}) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (lower) SizedBox(height: titleRoom(context)),
          ...parts,
        ],
      );
      if (!fit(context, box.maxWidth)) return column([...first, ...second]);
      return Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: apart,
        children: [
          Expanded(
            flex: shares.$1,
            child: FocusTraversalGroup(
              child: column(
                first.isEmpty ? second : first,
                lower: untitled.$1 && first.isNotEmpty,
              ),
            ),
          ),
          Expanded(
            flex: shares.$2,
            child: FocusTraversalGroup(
              child: column(
                first.isEmpty ? const [] : second,
                lower: untitled.$2,
              ),
            ),
          ),
        ],
      );
    },
  );
}

class PaneFlow extends StatelessWidget {
  const PaneFlow(
    this.usual, {
    required this.head,
    required this.first,
    required this.second,
    this.untitled = (false, false),
    super.key,
  });
  final (bool, bool) untitled;
  final List<Widget> usual, head, first, second;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: SettingsPane.holds(context)
        ? [...head, PaneColumns(first, second, untitled: untitled)]
        : usual,
  );
}
