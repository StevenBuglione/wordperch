import 'package:flutter/material.dart';

import 'glass_surface.dart';
import 'motion.dart';
import 'press.dart';
import 'tones.dart';
import 'wp_glyph.dart';

class PhoneComposer extends StatelessWidget {
  const PhoneComposer({
    super.key,
    required this.field,
    this.leading,
    required this.trailing,
  });

  final Widget field, trailing;
  final Widget? leading;

  @override
  Widget build(BuildContext context) => GlassSurface(
    radius: 28,
    overArtwork: true,
    child: Padding(
      padding: const EdgeInsets.all(6),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          ?leading,
          Expanded(
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 44),
              child: Align(
                heightFactor: 1,
                alignment: AlignmentDirectional.centerStart,
                child: field,
              ),
            ),
          ),
          trailing,
        ],
      ),
    ),
  );
}

class ComposerButton extends StatelessWidget {
  const ComposerButton(
    this.label,
    this.icon,
    this.onTap, {
    super.key,
    this.primary = false,
  });

  final String label;
  final IconData icon;
  final VoidCallback onTap;
  final bool primary;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final face = Container(
      width: 36,
      height: 36,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: primary ? tones.ink : tones.control,
      ),
      child: WpGlyph(icon, size: 22, color: primary ? tones.canvas : tones.ink),
    );
    return Press(
      label,
      onTap,
      SizedBox.square(
        dimension: 44,
        child: Center(
          child: primary
              ? TweenAnimationBuilder<double>(
                  tween: Tween(begin: .7, end: 1),
                  duration: motion(context, 170),
                  curve: Curves.easeOutCubic,
                  builder: (_, scale, child) =>
                      Transform.scale(scale: scale, child: child),
                  child: face,
                )
              : face,
        ),
      ),
    );
  }
}
