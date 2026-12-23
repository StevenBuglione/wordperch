import 'package:flutter/widgets.dart';

import '../ui/glass_surface.dart';
import 'phone_chrome.dart';

class ReachTop extends StatelessWidget {
  const ReachTop(this.builder, {super.key});
  final Widget Function(BuildContext context, double status) builder;

  @override
  Widget build(BuildContext context) {
    final status = PhoneChrome.statusOf(context);
    if (status == 0) return builder(context, 0);
    return LayoutBuilder(
      builder: (context, box) => OverflowBox(
        alignment: Alignment.bottomCenter,
        minHeight: box.maxHeight + status,
        maxHeight: box.maxHeight + status,
        child: builder(context, status),
      ),
    );
  }
}

class StatusRoom extends StatelessWidget {
  const StatusRoom(this.status, {super.key});
  final double status;

  @override
  Widget build(BuildContext context) =>
      PinnedHeaderSliver(child: SizedBox(height: status));
}

class PageTop extends InheritedWidget {
  const PageTop({
    required this.heading,
    this.held,
    required super.child,
    super.key,
  });
  final Widget heading;
  final Widget? held;

  static PageTop? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PageTop>();

  List<Widget> slivers(double status) => [
    StatusRoom(status),
    SliverToBoxAdapter(child: FloatingControls(child: heading)),
    if (held case final controls?)
      PinnedHeaderSliver(child: FloatingControls(child: controls)),
  ];

  @override
  bool updateShouldNotify(PageTop old) =>
      old.heading != heading || old.held != held;
}
