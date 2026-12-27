import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'form_card.dart';
import 'motion.dart';
import 'tokens.dart';
import 'tones.dart';

const sheetBarrier = Color(0x62000000);

enum SheetMotion {
  panel(335, 255),
  form(385, 290),
  preview(475, 335);

  const SheetMotion(this.open, this.close);
  final int open, close;
}

Future<T?> showReaderSheet<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  RouteSettings? routeSettings,
  BoxConstraints? constraints,
  Color? backgroundColor,
  Color? barrierColor,
  SheetMotion timing = SheetMotion.panel,
  bool rounded = false,
  bool edgeToEdge = false,
  bool showsBehind = false,
  AnimationStyle? sheetAnimationStyle,
}) {
  final display = displayOf(context);
  final phone = display.mobile;
  final tones = phone
      ? Tones.of(
          context,
        ).forPhone(increasedContrast: MediaQuery.highContrastOf(context))
      : Tones.of(context);
  final shade = showsBehind
      ? Colors.transparent
      : AccessScope.opaque(context) && !(phone && barrierColor != null)
      ? tones.canvas.withValues(alpha: .94)
      : barrierColor ?? sheetBarrier;
  if (display.roomy && rounded && !showsBehind) {
    return showFormCard<T>(
      context: context,
      settings: routeSettings,
      constraints: constraints,
      color: backgroundColor,
      barrier: shade,
      builder: (_) => ToneScope(tones, child: Builder(builder: builder)),
    );
  }
  return showModalBottomSheet<T>(
    context: context,
    useRootNavigator: true,
    routeSettings: routeSettings,
    isScrollControlled: true,
    useSafeArea: !edgeToEdge,
    showDragHandle: false,
    constraints: constraints,
    elevation: 0,
    shape: rounded
        ? const RoundedSuperellipseBorder(
            borderRadius: BorderRadius.vertical(
              top: Radius.circular(UiCorner.sheet),
            ),
          )
        : null,
    clipBehavior: rounded ? Clip.antiAlias : Clip.none,
    barrierColor: shade,
    backgroundColor: backgroundColor,
    sheetAnimationStyle:
        sheetAnimationStyle ??
        (phone && !MediaQuery.disableAnimationsOf(context)
            ? AnimationStyle(
                duration: SpringCurve.sheet.time,
                reverseDuration: SpringCurve.lower.time,
                curve: SpringCurve.sheet,
                reverseCurve: SpringCurve.lower.flipped,
              )
            : AnimationStyle(
                duration: motion(context, timing.open),
                reverseDuration: motion(context, timing.close),
              )),
    builder: (c) => phone
        ? ToneScope(
            tones,
            child: edgeToEdge
                ? Builder(builder: builder)
                : SheetHeaderPull(child: Builder(builder: builder)),
          )
        : builder(c),
  );
}

class SheetHeaderPull extends StatefulWidget {
  const SheetHeaderPull({required this.child, super.key});
  final Widget child;

  @override
  State<SheetHeaderPull> createState() => _PullState();
}

class _PullState extends State<SheetHeaderPull> {
  PointerDownEvent? start;

  void up(PointerUpEvent e) {
    final from = start;
    if (from == null || from.pointer != e.pointer) return;
    start = null;
    final distance = e.position - from.position;
    final height = context.size?.height ?? MediaQuery.sizeOf(context).height;
    final threshold = (height * .17).clamp(72.0, 156.0);
    if (distance.dy < threshold || distance.dx.abs() > distance.dy * .75) {
      return;
    }
    final route = ModalRoute.of(context);
    if (route is! ModalBottomSheetRoute) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted &&
          route.isCurrent &&
          route.animation?.status != AnimationStatus.reverse) {
        unawaited(route.navigator?.maybePop());
      }
    });
    WidgetsBinding.instance.scheduleFrame();
  }

  @override
  Widget build(BuildContext context) => Listener(
    behavior: HitTestBehavior.translucent,
    onPointerDown: (e) {
      start = start == null && e.localPosition.dy <= 72 ? e : null;
    },
    onPointerMove: (e) {
      final from = start;
      if (from == null || from.pointer != e.pointer) return;
      final distance = e.position - from.position;
      if (distance.dy < -10 ||
          distance.dx.abs() > 14 && distance.dx.abs() > distance.dy) {
        start = null;
      }
    },
    onPointerCancel: (_) => start = null,
    onPointerUp: up,
    child: widget.child,
  );
}

class SheetGrip extends StatelessWidget {
  const SheetGrip({super.key});

  @override
  Widget build(BuildContext context) =>
      FormCard.holds(context) ? const SizedBox(height: 20) : _grip(context);

  Widget _grip(BuildContext context) => Center(
    child: Container(
      height: 5,
      width: 36,
      margin: const EdgeInsets.only(top: 7, bottom: 4),
      decoration: BoxDecoration(
        color: Tones.of(context).ink.withValues(alpha: .28),
        borderRadius: BorderRadius.circular(4),
      ),
    ),
  );
}
