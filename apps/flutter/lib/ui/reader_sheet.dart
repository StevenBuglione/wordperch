import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'form_card.dart';
import 'motion.dart';
import 'sheet_pull.dart';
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
  final shape = rounded
      ? const RoundedSuperellipseBorder(
          borderRadius: BorderRadius.vertical(
            top: Radius.circular(UiCorner.sheet),
          ),
        )
      : null;
  final clip = rounded ? Clip.antiAlias : Clip.none;
  final pulls = !display.couch && !edgeToEdge;
  return showModalBottomSheet<T>(
    context: context,
    useRootNavigator: true,
    routeSettings: routeSettings,
    isScrollControlled: true,
    useSafeArea: !edgeToEdge,
    enableDrag: !pulls,
    showDragHandle: false,
    constraints: constraints,
    elevation: 0,
    shape: pulls ? null : shape,
    clipBehavior: pulls ? Clip.none : clip,
    barrierColor: shade,
    backgroundColor: pulls ? Colors.transparent : backgroundColor,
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
    builder: (_) {
      final content = Builder(builder: builder);
      final sheet = pulls
          ? SheetPull(
              child: _Face(
                color: backgroundColor,
                shape: shape,
                clip: clip,
                child: content,
              ),
            )
          : content;
      return phone ? ToneScope(tones, child: sheet) : sheet;
    },
  );
}

class _Face extends StatelessWidget {
  const _Face({
    required this.color,
    required this.shape,
    required this.clip,
    required this.child,
  });
  final Color? color;
  final ShapeBorder? shape;
  final Clip clip;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context), sheets = theme.bottomSheetTheme;
    return Material(
      color:
          color ??
          sheets.modalBackgroundColor ??
          sheets.backgroundColor ??
          theme.colorScheme.surfaceContainerLow,
      shape: shape ?? sheets.shape,
      clipBehavior: clip,
      child: child,
    );
  }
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
