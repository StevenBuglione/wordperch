import 'package:flutter/widgets.dart';

import '../../../data/book_trailers.dart';

class HomeWindow extends StatefulWidget {
  const HomeWindow(this.trailers, {required this.child, super.key});
  final HomeTrailers trailers;
  final Widget child;

  @override
  State<HomeWindow> createState() => _HomeWindowState();
}

class _HomeWindowState extends State<HomeWindow> {
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    widget.trailers.homeShows(on: TickerMode.valuesOf(context).enabled);
  }

  @override
  void dispose() {
    widget.trailers.homeShows(on: false);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
