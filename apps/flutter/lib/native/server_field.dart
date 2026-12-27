import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../reader/i18n/language.dart';
import '../reader/page_icons.dart';
import '../ui/couch/field.dart';
import '../ui/couch/standing.dart';
import '../ui/hint_ink.dart';

class ServerField extends StatefulWidget {
  const ServerField(
    this.controller, {
    required this.tv,
    required this.go,
    super.key,
  });
  final TextEditingController controller;
  final bool tv;
  final VoidCallback? go;
  @override
  State<ServerField> createState() => _ServerField();
}

class _ServerField extends State<ServerField> {
  final node = FocusNode();
  final target = FocusNode();
  bool editing = false;
  @override
  void dispose() {
    node.dispose();
    target.dispose();
    super.dispose();
  }

  void close() {
    if (!editing) return;
    setState(() => editing = false);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && target.canRequestFocus && target.context != null) {
        target.requestFocus();
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final tv = widget.tv, tones = Tones.of(context);
    final hint = context.words.settingsServerAddress;
    const example = 'books.example.com';
    const size = 16.0;
    final quiet = tones.isDark ? const Color(0xffa1a1a6) : tones.secondary;
    final icon = PageIcon.server.glyph(quiet, size: 20);
    final shape = BorderRadius.circular(22);
    final fill = tones.isDark ? const Color(0xff19191a) : tones.control;
    if (tv && !editing) {
      final typed = widget.controller.text;
      return Press(
        [hint, if (typed.isNotEmpty) typed].join(', '),
        () {
          if (widget.go != null) setState(() => editing = true);
        },
        Builder(
          builder: (context) {
            final tones = Tones.of(context);
            return Container(
              height: 84,
              padding: const EdgeInsets.symmetric(horizontal: 24),
              decoration: BoxDecoration(
                color: Standing.of(context) ? null : CouchField.quiet(tones),
                borderRadius: BorderRadius.circular(UiCorner.group),
              ),
              child: Row(
                spacing: 24,
                children: [
                  PageIcon.server.glyph(tones.ink, size: 31),
                  Expanded(
                    child: text(
                      typed.isEmpty ? example : typed,
                      31,
                      weight: FontWeight.w600,
                      color: typed.isEmpty ? tones.secondary : tones.ink,
                      lines: 1,
                    ),
                  ),
                ],
              ),
            );
          },
        ),
        focusNode: target,
        first: true,
        radius: UiCorner.group,
      );
    }
    final field = Semantics(
      label: hint,
      child: TextField(
        controller: widget.controller,
        focusNode: node,
        autofocus: true,
        enabled: widget.go != null,
        autocorrect: false,
        enableSuggestions: false,
        enableIMEPersonalizedLearning: false,
        keyboardType: TextInputType.url,
        textInputAction: TextInputAction.done,
        onSubmitted: (_) {
          close();
          widget.go?.call();
        },
        style: type(size, color: tones.ink).copyWith(letterSpacing: 0),
        decoration: InputDecoration(
          hintText: example,
          fillColor: fill,
          isDense: true,
          border: OutlineInputBorder(
            borderRadius: shape,
            borderSide: BorderSide.none,
          ),
          enabledBorder: OutlineInputBorder(
            borderRadius: shape,
            borderSide: BorderSide.none,
          ),
          hintStyle: type(
            size,
            color: hintInk(context),
          ).copyWith(letterSpacing: 0),
          prefixIcon: Padding(
            padding: const EdgeInsets.only(left: 14, right: 10),
            child: icon,
          ),
          prefixIconConstraints: const BoxConstraints(
            minWidth: 44,
            minHeight: 20,
          ),
          contentPadding: const EdgeInsets.symmetric(
            horizontal: 16,
            vertical: 11,
          ),
          focusedBorder: OutlineInputBorder(
            borderRadius: shape,
            borderSide: BorderSide(color: tones.ink, width: 2),
          ),
        ),
      ),
    );
    if (!tv) return field;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (done, _) {
        if (!done) close();
      },
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.escape): close,
          const SingleActivator(LogicalKeyboardKey.arrowDown): close,
        },
        child: Semantics(
          label: hint,
          child: CouchField(
            widget.controller,
            node,
            hint: example,
            icon: PageIcon.server.icon,
            keyboard: TextInputType.url,
            first: true,
            leaves: false,
            submit: (_) {
              close();
              widget.go?.call();
            },
          ),
        ),
      ),
    );
  }
}
