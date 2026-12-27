import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'perch/look.dart';
import 'phone_sign_in.dart';

bool get iosSavesOnePassword =>
    !kIsWeb && defaultTargetPlatform == TargetPlatform.iOS;

class LoginFields extends StatelessWidget {
  const LoginFields({required this.proven, required this.child, super.key});
  final bool proven;
  final Widget child;

  @override
  Widget build(BuildContext context) => AutofillGroup(
    onDisposeAction: proven
        ? AutofillContextAction.commit
        : AutofillContextAction.cancel,
    child: child,
  );
}

class PasswordField extends StatefulWidget {
  const PasswordField(
    this.controller, {
    required this.label,
    this.enabled = true,
    this.known = false,
    this.onChanged,
    this.onSubmitted,
    this.focus,
    super.key,
  });
  final TextEditingController controller;
  final String label;
  final bool enabled, known;
  final ValueChanged<String>? onChanged;
  final VoidCallback? onSubmitted;
  final FocusNode? focus;

  @override
  State<PasswordField> createState() => _PasswordFieldState();
}

class _PasswordFieldState extends State<PasswordField> {
  bool shown = false;

  @override
  Widget build(BuildContext context) => FieldName(
    widget.label,
    TextField(
      controller: widget.controller,
      focusNode: widget.focus,
      enabled: widget.enabled,
      obscureText: !shown,
      autocorrect: false,
      enableSuggestions: false,
      enableIMEPersonalizedLearning: false,
      autofillHints: switch (widget.known) {
        false => const [AutofillHints.newPassword],
        true when iosSavesOnePassword => null,
        true => const [AutofillHints.password],
      },
      textInputAction: widget.onSubmitted == null
          ? TextInputAction.next
          : TextInputAction.go,
      decoration: phoneCredential(context, widget.label).copyWith(
        suffixIcon: PasswordEye(
          shown: shown,
          onTap: () => setState(() => shown = !shown),
        ),
      ),
      onChanged: widget.onChanged,
      onSubmitted: switch (widget.onSubmitted) {
        final submit? => (_) => submit(),
        null => null,
      },
    ),
  );
}

class PasswordEye extends StatelessWidget {
  const PasswordEye({required this.shown, required this.onTap, super.key});
  final bool shown;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => PhoneGlyphButton(
    shown ? context.words.passwordHide : context.words.passwordShow,
    shown ? Icons.visibility_off_outlined : Icons.visibility_outlined,
    onTap,
    color: PerchLook.quiet(context),
  );
}

class PhoneGlyphButton extends StatelessWidget {
  const PhoneGlyphButton(
    this.label,
    this.icon,
    this.onTap, {
    this.color,
    super.key,
  });
  final String label;
  final IconData icon;
  final VoidCallback onTap;
  final Color? color;

  @override
  Widget build(BuildContext context) => IconButton(
    onPressed: onTap,
    tooltip: label,
    constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
    splashColor: Colors.transparent,
    highlightColor: Colors.transparent,
    icon: WpGlyph(icon, size: 21, color: color ?? PerchLook.accent(context)),
  );
}
