import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../library_session.dart';
import '../primary_bar.dart';
import 'frame.dart';
import 'room.dart';

class WideBody extends InheritedWidget {
  const WideBody(this.page, {this.seat, required super.child, super.key});
  final Widget page;
  final HeldSeat? seat;

  static WideBody? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<WideBody>();

  @override
  bool updateShouldNotify(WideBody old) => old.page != page || old.seat != seat;
}

class WideNested extends StatelessWidget {
  const WideNested(
    this.session,
    this.nav,
    this.page, {
    required this.held,
    this.seat,
    super.key,
  });
  final LibrarySession session;
  final PrimaryBar nav;
  final Widget page;
  final Widget? held;
  final HeldSeat? seat;

  @override
  Widget build(BuildContext context) {
    final canvas = Tones.of(context).navigationCanvas;
    return Scaffold(
      backgroundColor: canvas,
      resizeToAvoidBottomInset: false,
      body: WideFrame(
        nav: nav,
        session: session,
        light: ColoredBox(color: canvas),
        held: held,
        seat: seat,
        child: page,
      ),
    );
  }
}
