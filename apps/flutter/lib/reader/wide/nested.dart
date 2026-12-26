import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../library_session.dart';
import '../primary_bar.dart';
import 'frame.dart';

class WideBody extends InheritedWidget {
  const WideBody(this.page, {required super.child, super.key});
  final Widget page;

  static Widget? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<WideBody>()?.page;

  @override
  bool updateShouldNotify(WideBody old) => old.page != page;
}

class WideNested extends StatelessWidget {
  const WideNested(
    this.session,
    this.nav,
    this.page, {
    required this.held,
    super.key,
  });
  final LibrarySession session;
  final PrimaryBar nav;
  final Widget page;
  final Widget? held;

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
        child: page,
      ),
    );
  }
}
