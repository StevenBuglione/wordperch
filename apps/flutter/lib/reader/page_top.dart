import 'package:material_ui/material_ui.dart';

import '../ui/clear_top.dart';
import '../ui/glass_surface.dart';
import '../ui/riding_title.dart';
import '../ui/said_afresh.dart';
import '../ui/spoken_turn.dart';
import '../ui/standing_title.dart';
import 'phone_chrome.dart';
import 'settings/pane.dart';

class ReachTop extends StatefulWidget {
  const ReachTop(
    this.builder, {
    this.heading,
    this.held,
    this.light,
    this.fades = true,
    super.key,
  });
  final Widget Function(BuildContext context, double status) builder;
  final Widget? heading, held;
  final Widget Function(Widget page)? light;
  final bool fades;

  static double roomOf(BuildContext context) => SettingsPane.of(context) == null
      ? PhoneChrome.statusOf(context)
      : MediaQuery.paddingOf(context).top;

  @override
  State<ReachTop> createState() => _ReachTopState();
}

class _ReachTopState extends State<ReachTop> {
  final _kept = GlobalKey();

  Widget _content(double room) => SaidAfresh(
    key: _kept,
    child: Builder(builder: (context) => widget.builder(context, room)),
  );

  @override
  Widget build(BuildContext context) {
    final pane = SettingsPane.of(context);
    final status = ReachTop.roomOf(context);
    final page = switch (widget.heading) {
      final title? => _Headed(
        status,
        title,
        widget.held,
        _content,
        widget.light ?? (page) => page,
      ),
      _ when widget.fades => ClearTop(
        clock: pane?.clock ?? status,
        child: _content(status),
      ),
      _ => _content(status),
    };
    if (status == 0 || pane != null) return page;
    return LayoutBuilder(
      builder: (context, box) => OverflowBox(
        alignment: Alignment.bottomCenter,
        minHeight: box.maxHeight + status,
        maxHeight: box.maxHeight + status,
        child: page,
      ),
    );
  }
}

class _Headed extends StatelessWidget {
  const _Headed(this.status, this.heading, this.held, this.content, this.light);
  final double status;
  final Widget heading;
  final Widget? held;
  final Widget Function(double room) content;
  final Widget Function(Widget page) light;

  @override
  Widget build(BuildContext context) {
    final around = MediaQuery.of(context);
    final row = FloatingControls(child: heading);
    final still = StillTop.of(context);
    final page = Scaffold(
      primary: false,
      backgroundColor: Colors.transparent,
      extendBodyBehindAppBar: true,
      resizeToAvoidBottomInset: false,
      appBar: PreferredSize(
        preferredSize: Size.fromHeight(around.size.height / 2),
        child: SpokenTurn(
          0,
          child: Padding(
            padding: EdgeInsets.only(top: status),
            child: switch (held) {
              final controls? => RidingBar(
                leaving: row,
                held: FloatingControls(child: controls),
              ),
              _ when still => Standing(row, reaches: false),
              _ => row,
            },
          ),
        ),
      ),
      body: Builder(
        builder: (context) {
          final room = MediaQuery.paddingOf(context).top;
          return SpokenTurn(
            1,
            child: MediaQuery(
              data: around,
              child: light(
                ClearTop(
                  clock: status + (still ? 48 : 0),
                  child: content(room),
                ),
              ),
            ),
          );
        },
      ),
    );
    return still ? TitleStand(child: page) : RidingTitles(child: page);
  }
}

class PageTop extends InheritedWidget {
  const PageTop({
    required this.heading,
    this.below,
    this.held,
    required super.child,
    super.key,
  });
  final Widget heading;
  final Widget? below, held;

  static PageTop? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PageTop>();

  List<Widget> slivers(double room) => [
    SliverToBoxAdapter(child: SizedBox(height: room)),
    if (below case final more?) SliverToBoxAdapter(child: more),
  ];

  @override
  bool updateShouldNotify(PageTop old) =>
      old.heading != heading || old.below != below || old.held != held;
}
