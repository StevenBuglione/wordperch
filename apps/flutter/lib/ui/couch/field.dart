import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tokens.dart';
import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'standing.dart';

class CouchField extends StatelessWidget {
  const CouchField(
    this.input,
    this.focus, {
    required this.hint,
    required this.icon,
    this.keyboard = TextInputType.none,
    this.change,
    this.submit,
    this.first = false,
    this.leaves = true,
    super.key,
  });
  final TextEditingController input;
  final FocusNode focus;
  final String hint;
  final IconData icon;
  final TextInputType keyboard;
  final ValueChanged<String>? change, submit;
  final bool first, leaves;

  static const _away = <ShortcutActivator, Intent>{
    SingleActivator(LogicalKeyboardKey.arrowUp): DirectionalFocusIntent(
      TraversalDirection.up,
      ignoreTextFields: false,
    ),
    SingleActivator(LogicalKeyboardKey.arrowDown): DirectionalFocusIntent(
      TraversalDirection.down,
      ignoreTextFields: false,
    ),
  };

  static Color quiet(Tones tones) => tones.ink.withValues(alpha: .09);

  @override
  Widget build(BuildContext context) => leaves
      ? Shortcuts(shortcuts: _away, child: _field(context))
      : _field(context);

  Widget _field(BuildContext context) => ListenableBuilder(
    listenable: focus,
    builder: (context, _) {
      final on = focus.hasFocus;
      final tones = on ? Tones.focused : Tones.of(context);
      return Standing(
        on,
        child: TextField(
          controller: input,
          focusNode: focus,
          autofocus: first,
          autocorrect: false,
          enableSuggestions: false,
          enableIMEPersonalizedLearning: false,
          keyboardType: keyboard,
          textInputAction: TextInputAction.done,
          onChanged: change,
          onSubmitted: submit,
          cursorColor: tones.ink,
          style: type(31, weight: FontWeight.w600, color: tones.ink),
          decoration: InputDecoration(
            contentPadding: const EdgeInsets.symmetric(vertical: 22),
            prefixIcon: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 24),
              child: WpGlyph(icon, size: 31, color: tones.ink),
            ),
            hintText: hint,
            hintStyle: type(29, color: tones.secondary),
            filled: true,
            fillColor: on ? tones.canvas : quiet(tones),
            border: OutlineInputBorder(
              borderSide: BorderSide.none,
              borderRadius: BorderRadius.circular(UiCorner.group),
            ),
          ),
        ),
      );
    },
  );
}
