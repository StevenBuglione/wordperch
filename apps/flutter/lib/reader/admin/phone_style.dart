import 'package:material_ui/material_ui.dart';

import '../../ui/wp_glyph.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'common.dart';

class PhoneOwnerStyle extends StatelessWidget {
  const PhoneOwnerStyle({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = Tones.of(context);
    final wide = displayOf(context).roomy;
    final label = type(
      17,
      weight: FontWeight.w500,
      optical: true,
      tracking: -.3,
    );
    final body = type(17, color: colors.ink, tracking: -.12);
    final detail = type(15, color: colors.secondary, height: 1.35);
    return Theme(
      data: theme.copyWith(
        visualDensity: VisualDensity.standard,
        iconButtonTheme: IconButtonThemeData(
          style: IconButton.styleFrom(
            minimumSize: const Size.square(44),
            visualDensity: VisualDensity.standard,
          ),
        ),
        textTheme: theme.textTheme.copyWith(
          bodyMedium: detail,
          bodyLarge: body,
        ),
        textButtonTheme: TextButtonThemeData(
          style: TextButton.styleFrom(
            textStyle: label,
            minimumSize: const Size(44, 44),
            alignment: AlignmentDirectional.centerStart,
            padding: const EdgeInsets.symmetric(vertical: 9),
          ),
        ),
        outlinedButtonTheme: OutlinedButtonThemeData(
          style: OutlinedButton.styleFrom(
            textStyle: label,
            minimumSize: const Size(44, 46),
            side: BorderSide.none,
            backgroundColor: colors.surface(context),
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 10),
          ),
        ),
        filledButtonTheme: FilledButtonThemeData(
          style: FilledButton.styleFrom(
            backgroundColor: wide ? colors.ink : null,
            foregroundColor: wide ? colors.canvas : null,
            textStyle: label,
            minimumSize: const Size(44, 46),
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 10),
          ),
        ),
      ),
      child: child,
    );
  }
}

class OwnerAction extends StatelessWidget {
  const OwnerAction(this.label, this.icon, this.activate, {super.key});
  final String label;
  final IconData icon;
  final VoidCallback? activate;

  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).readerChrome) {
      return Align(
        alignment: AlignmentDirectional.centerStart,
        child: OutlinedButton.icon(
          onPressed: activate,
          icon: WpGlyph(icon),
          label: Text(label),
        ),
      );
    }
    final tones = Tones.of(context);
    final tint = activate == null ? tones.secondary : tones.accent;
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Material(
        color: preferenceSurface(context),
        borderRadius: BorderRadius.circular(24),
        clipBehavior: Clip.antiAlias,
        child: PhoneRow(
          label,
          leading: WpGlyph(icon, size: 23, color: tint),
          tint: tint,
          onTap: activate,
          disclosure: false,
        ),
      ),
    );
  }
}

typedef OwnerStep = ({String label, IconData icon, VoidCallback run});

class OwnerActions extends StatelessWidget {
  const OwnerActions(this.steps, {super.key});
  final List<OwnerStep> steps;

  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).readerChrome) {
      return actions([
        for (final step in steps) OwnerAction(step.label, step.icon, step.run),
      ]);
    }
    final tint = Tones.of(context).accent;
    return PhoneGroup([
      for (final step in steps)
        PhoneRow(
          step.label,
          leading: WpGlyph(step.icon, size: 23, color: tint),
          tint: tint,
          onTap: step.run,
          disclosure: false,
        ),
    ]);
  }
}
