import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoActivityIndicator;
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'haptics.dart';
import 'motion.dart';
import 'press.dart';
import 'tones.dart';
import 'typography.dart';
import 'wp_glyph.dart';

bool get returnAddsLine =>
    defaultTargetPlatform == TargetPlatform.iOS ||
    defaultTargetPlatform == TargetPlatform.android;

class PhoneComposer extends StatelessWidget {
  const PhoneComposer({
    super.key,
    required this.field,
    required this.action,
    this.attachment,
    this.add,
    this.choice,
    this.voice,
    this.compact = false,
    this.wide = false,
  });

  final Widget field, action;
  final Widget? attachment, add, choice, voice;
  final bool compact, wide;

  @override
  Widget build(BuildContext context) {
    final leading = add == null ? 14.0 : 0.0;
    return GlassSurface(
      radius: 26,
      overArtwork: true,
      child: Padding(
        padding: const EdgeInsets.all(4),
        child: compact
            ? Row(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  add ?? const SizedBox(width: 14),
                  Expanded(child: field),
                  action,
                ],
              )
            : Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  AnimatedSize(
                    duration: motion(context, 220),
                    curve: curve,
                    alignment: Alignment.bottomCenter,
                    child: attachment ?? const SizedBox(width: double.infinity),
                  ),
                  if (wide)
                    Flexible(
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.end,
                        children: [
                          add ?? const SizedBox(width: 14),
                          Expanded(child: field),
                          if (choice case final choice?)
                            Flexible(
                              flex: 0,
                              child: ConstrainedBox(
                                constraints: const BoxConstraints(
                                  maxWidth: 190,
                                ),
                                child: Padding(
                                  padding: const EdgeInsetsDirectional.only(
                                    start: 12,
                                  ),
                                  child: choice,
                                ),
                              ),
                            ),
                          ?voice,
                          action,
                        ],
                      ),
                    )
                  else ...[
                    Flexible(
                      child: Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 14),
                        child: field,
                      ),
                    ),
                    Row(
                      children: [
                        ?add,
                        Expanded(
                          child: Padding(
                            padding: EdgeInsetsDirectional.only(start: leading),
                            child: Align(
                              alignment: AlignmentDirectional.centerStart,
                              child: choice,
                            ),
                          ),
                        ),
                        ?voice,
                        action,
                      ],
                    ),
                  ],
                ],
              ),
      ),
    );
  }
}

InputDecoration composerInput(BuildContext context, String hint) =>
    InputDecoration(
      filled: false,
      border: InputBorder.none,
      isDense: true,
      hint: ExcludeSemantics(
        child: Text(
          hint,
          style: type(17, color: Tones.of(context).secondary, optical: true),
          maxLines: MediaQuery.textScalerOf(context).scale(17) > 24 ? 2 : 1,
          overflow: TextOverflow.ellipsis,
        ),
      ),
      contentPadding: const EdgeInsets.symmetric(vertical: 11.5),
    );

class ComposerChoice extends StatelessWidget {
  const ComposerChoice(this.label, this.onTap, {super.key});

  final String label;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final face = SizedBox(
      height: 44,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: text(
              label,
              15,
              color: tone.secondary,
              weight: FontWeight.w500,
              tracking: -.1,
              lines: 1,
            ),
          ),
          const SizedBox(width: 3),
          WpGlyph(Icons.expand_more, size: 16, color: tone.secondary),
          const SizedBox(width: 6),
        ],
      ),
    );
    final act = onTap;
    if (act == null) {
      return Semantics(
        button: true,
        enabled: false,
        label: label,
        excludeSemantics: true,
        child: face,
      );
    }
    return Press(label, act, face, radius: 12, grow: false);
  }
}

class ComposerButton extends StatelessWidget {
  const ComposerButton(this.label, this.icon, this.onTap, {super.key});

  final String label;
  final IconData icon;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Press(
    label,
    onTap,
    SizedBox.square(
      dimension: 44,
      child: Center(
        child: WpGlyph(icon, size: 24, color: Tones.of(context).ink),
      ),
    ),
  );
}

class ComposerAction extends StatelessWidget {
  const ComposerAction(
    this.label,
    this.icon,
    this.onTap, {
    this.waiting = false,
    super.key,
  });

  final String label;
  final IconData icon;
  final VoidCallback? onTap;
  final bool waiting;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final act = waiting ? null : onTap;
    final solid = waiting || act != null;
    final face = SizedBox.square(
      dimension: 44,
      child: Center(
        child: AnimatedContainer(
          duration: motion(context, 180),
          curve: curve,
          width: 36,
          height: 36,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: solid ? tone.ink : tone.control,
          ),
          child: AnimatedSwitcher(
            duration: motion(context, 180),
            switchInCurve: curve,
            switchOutCurve: curve,
            transitionBuilder: (child, progress) => FadeTransition(
              opacity: progress,
              child: ScaleTransition(
                scale: Tween<double>(begin: .6, end: 1).animate(progress),
                child: child,
              ),
            ),
            child: waiting
                ? CupertinoActivityIndicator(color: tone.canvas, radius: 9)
                : WpGlyph(
                    icon,
                    key: ValueKey(icon),
                    size: 21,
                    color: solid ? tone.canvas : tone.secondary,
                  ),
          ),
        ),
      ),
    );
    if (act == null) {
      return Semantics(
        button: true,
        enabled: false,
        label: label,
        excludeSemantics: true,
        child: face,
      );
    }
    return Press(label, () {
      Haptics.press();
      act();
    }, face);
  }
}
