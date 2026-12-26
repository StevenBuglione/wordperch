import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'motion.dart';
import 'tokens.dart';

class FormCard extends InheritedWidget {
  const FormCard({required super.child, super.key});

  static bool holds(BuildContext context) =>
      context.getInheritedWidgetOfExactType<FormCard>() != null;

  @override
  bool updateShouldNotify(FormCard old) => false;
}

Future<T?> showFormCard<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  required Color? color,
  required Color barrier,
  BoxConstraints? constraints,
  RouteSettings? settings,
}) => showGeneralDialog<T>(
  context: context,
  useRootNavigator: false,
  routeSettings: settings,
  barrierDismissible: true,
  barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
  barrierColor: barrier,
  transitionDuration: motion(context, 320),
  transitionBuilder: (_, shown, _, card) {
    final eased = CurvedAnimation(
      parent: shown,
      curve: curve,
      reverseCurve: Curves.easeInCubic,
    );
    return FadeTransition(
      opacity: eased,
      child: SlideTransition(
        position: Tween(
          begin: const Offset(0, .05),
          end: Offset.zero,
        ).animate(eased),
        child: card,
      ),
    );
  },
  pageBuilder: (_, _, _) => _Card(
    constraints: constraints ?? const BoxConstraints(),
    color: color,
    child: Builder(builder: builder),
  ),
);

class _Card extends StatelessWidget {
  const _Card({
    required this.constraints,
    required this.color,
    required this.child,
  });
  final BoxConstraints constraints;
  final Color? color;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final around = MediaQuery.of(context);
    return Padding(
      padding:
          around.padding +
          around.viewInsets +
          const EdgeInsets.symmetric(horizontal: 24, vertical: 20),
      child: Center(
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: math.min(constraints.maxWidth, UiSize.sheet),
            maxHeight: math.min(constraints.maxHeight, 760),
          ),
          child: Material(
            color: color,
            clipBehavior: Clip.antiAlias,
            shape: const RoundedSuperellipseBorder(
              borderRadius: BorderRadius.all(Radius.circular(UiCorner.sheet)),
            ),
            child: MediaQuery(
              data: around.copyWith(
                padding: EdgeInsets.zero,
                viewPadding: EdgeInsets.zero,
                viewInsets: EdgeInsets.zero,
              ),
              child: FormCard(child: child),
            ),
          ),
        ),
      ),
    );
  }
}
