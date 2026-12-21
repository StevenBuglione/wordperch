import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/menu_pull.dart';
import '../../ui/motion.dart';

typedef PassageBuilder<T> =
    Widget Function(BuildContext context, void Function(T? value) finish);

class PassageDeck<T> extends StatefulWidget {
  const PassageDeck({required this.child, super.key});
  final Widget child;

  @override
  State<PassageDeck<T>> createState() => PassageDeckState<T>();
}

class PassageDeckState<T> extends State<PassageDeck<T>> {
  PassageBuilder<T>? _detail;
  Completer<T?>? _result;

  Future<T?> present(PassageBuilder<T> builder) {
    if (_result != null) return Future.value();
    final result = Completer<T?>();
    setState(() {
      _result = result;
      _detail = builder;
    });
    return result.future;
  }

  bool back([T? value]) {
    final result = _result;
    if (result == null) return false;
    setState(() {
      _detail = null;
      _result = null;
    });
    result.complete(value);
    return true;
  }

  @override
  void dispose() {
    _result?.complete();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final detail = _detail;
    return Stack(
      fit: StackFit.expand,
      children: [
        ExcludeFocus(
          excluding: detail != null,
          child: Offstage(offstage: detail != null, child: widget.child),
        ),
        if (detail != null)
          TweenAnimationBuilder<double>(
            tween: Tween(begin: 1, end: 0),
            duration: motion(context, 245),
            curve: curve,
            builder: (c, v, child) => FractionalTranslation(
              translation: Offset(v * .13, 0),
              child: Opacity(opacity: 1 - v, child: child),
            ),
            child: MenuPull(
              onDismiss: back,
              child: Builder(builder: (c) => detail(c, back)),
            ),
          ),
      ],
    );
  }
}
