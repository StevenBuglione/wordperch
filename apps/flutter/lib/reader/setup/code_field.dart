import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import '../../ui/typography.dart';
import '../perch/look.dart';
import '../phone_sign_in.dart';

class CodeField extends StatefulWidget {
  const CodeField(
    this.controller, {
    required this.label,
    required this.changed,
    this.focusNode,
    this.enabled = true,
    this.action = TextInputAction.next,
    this.submit,
    this.decoration,
    this.read,
    super.key,
  });
  final TextEditingController controller;
  final String label;
  final VoidCallback changed;
  final FocusNode? focusNode;
  final bool enabled;
  final TextInputAction action;
  final VoidCallback? submit;
  final InputDecoration? decoration;
  final String? Function(String entry)? read;

  @override
  State<CodeField> createState() => _CodeFieldState();
}

class _CodeFieldState extends State<CodeField> {
  late final own = widget.focusNode == null ? FocusNode() : null;
  FocusNode get focus => widget.focusNode ?? own!;

  @override
  void dispose() {
    own?.dispose();
    super.dispose();
  }

  Future<void> paste() async {
    try {
      final data = await Clipboard.getData(Clipboard.kTextPlain);
      if (!mounted) return;
      final entry = data?.text?.trim() ?? '';
      if (entry.isEmpty) return focus.requestFocus();
      widget.controller.text = widget.read?.call(entry) ?? entry;
      widget.changed();
    } on Object catch (_) {
      if (mounted) focus.requestFocus();
    }
  }

  @override
  Widget build(BuildContext context) => Row(
    children: [
      Expanded(
        child: FieldName(
          widget.label,
          TextField(
            controller: widget.controller,
            focusNode: focus,
            enabled: widget.enabled,
            minLines: 1,
            maxLines: 5,
            autocorrect: false,
            enableSuggestions: false,
            enableIMEPersonalizedLearning: false,
            smartDashesType: SmartDashesType.disabled,
            smartQuotesType: SmartQuotesType.disabled,
            keyboardType: TextInputType.visiblePassword,
            textInputAction: widget.action,
            autofillHints: null,
            style: type(17, color: Tones.of(context).ink),
            decoration:
                widget.decoration ?? phoneCredential(context, widget.label),
            onChanged: (_) => widget.changed(),
            onSubmitted: switch (widget.submit) {
              final submit? => (_) => submit(),
              null => null,
            },
          ),
        ),
      ),
      ValueListenableBuilder(
        valueListenable: widget.controller,
        builder: (context, value, _) => value.text.isEmpty
            ? Padding(
                padding: const EdgeInsetsDirectional.only(end: 8),
                child: TextButton(
                  onPressed: widget.enabled ? paste : null,
                  style: TextButton.styleFrom(
                    foregroundColor: PerchLook.accent(context),
                  ),
                  child: Text(
                    MaterialLocalizations.of(context).pasteButtonLabel,
                  ),
                ),
              )
            : const SizedBox.shrink(),
      ),
    ],
  );
}
