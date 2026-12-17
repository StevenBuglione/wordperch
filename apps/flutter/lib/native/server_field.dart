import '../reader/page_icons.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../kit.dart';
import '../reader/i18n/language.dart';

/// On a TV, focus travels past the address without bringing up the IME.
/// Select starts editing. A phone or tablet enters the field directly.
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
    final size = tv ? 24.0 : 16.0;
    final quiet = tones == Tones.dark
        ? const Color(0xffa1a1a6)
        : tones.secondary;
    final icon = PageIcon.server.glyph(quiet, size: tv ? 24 : 20);
    final shape = BorderRadius.circular(tv ? 32 : 22);
    final fill = tones == Tones.dark ? const Color(0xff19191a) : tones.control;
    if (tv && !editing) {
      return Semantics(
        label: hint,
        child: TextButton(
          focusNode: target,
          style:
              TextButton.styleFrom(
                shape: RoundedRectangleBorder(borderRadius: shape),
                minimumSize: const Size(0, 64),
                backgroundColor: fill,
                foregroundColor: tones.ink,
                padding: const EdgeInsets.symmetric(horizontal: 28),
              ).copyWith(
                side: WidgetStateProperty.resolveWith(
                  (s) => s.contains(WidgetState.focused)
                      ? BorderSide(color: tones.ink, width: 4)
                      : null,
                ),
              ),
          onPressed: widget.go == null
              ? null
              : () => setState(() => editing = true),
          child: Row(
            spacing: 10,
            children: [
              icon,
              Expanded(
                child: Text(
                  widget.controller.text.isEmpty
                      ? example
                      : widget.controller.text,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: type(
                    size,
                    color: widget.controller.text.isEmpty
                        ? tones.secondary
                        : tones.ink,
                  ),
                ),
              ),
            ],
          ),
        ),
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
          hintStyle: type(size, color: quiet).copyWith(letterSpacing: 0),
          prefixIcon: Padding(
            padding: EdgeInsets.only(left: tv ? 28 : 14, right: 10),
            child: icon,
          ),
          prefixIconConstraints: BoxConstraints(
            minWidth: tv ? 62 : 44,
            minHeight: tv ? 24 : 20,
          ),
          contentPadding: EdgeInsets.symmetric(
            horizontal: 16,
            vertical: tv ? 16 : 11,
          ),
          focusedBorder: OutlineInputBorder(
            borderRadius: shape,
            borderSide: BorderSide(color: tones.ink, width: tv ? 4 : 2),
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
        child: field,
      ),
    );
  }
}
