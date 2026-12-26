import 'package:cupertino_ui/cupertino_ui.dart';

class DialogChoice extends StatelessWidget {
  const DialogChoice({
    required this.onPressed,
    required this.child,
    this.isDefaultAction = false,
    this.isDestructiveAction = false,
    super.key,
  });

  final VoidCallback onPressed;
  final Widget child;
  final bool isDefaultAction;
  final bool isDestructiveAction;

  static const _size = 14.0;
  static const _namedByFlutterUpTo = 1.4;

  @override
  Widget build(BuildContext context) => CupertinoDialogAction(
    onPressed: onPressed,
    isDefaultAction: isDefaultAction,
    isDestructiveAction: isDestructiveAction,
    child:
        MediaQuery.textScalerOf(context).scale(_size) >
            _size * _namedByFlutterUpTo
        ? Semantics(button: true, onTap: onPressed, child: child)
        : child,
  );
}
