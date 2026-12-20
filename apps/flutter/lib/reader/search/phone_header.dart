import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class PhoneSearchHeader extends StatefulWidget {
  const PhoneSearchHeader({
    required this.controller,
    required this.account,
    required this.back,
    required this.edit,
    required this.submit,
    super.key,
  });

  final TextEditingController controller;
  final Widget account;
  final VoidCallback back;
  final ValueChanged<String> edit, submit;

  @override
  State<PhoneSearchHeader> createState() => _PhoneSearchHeaderState();
}

class _PhoneSearchHeaderState extends State<PhoneSearchHeader> {
  final focus = FocusNode();
  @override
  void dispose() {
    focus.dispose();
    super.dispose();
  }

  void clear() {
    widget.controller.clear();
    widget.submit('');
    focus.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final display = displayOf(context);
    final short = display.short;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final compact = short && keyboard;
    final size = short || display.w < 400 ? 18.0 : 19.0;
    final title = Semantics(
      header: true,
      child: PhoneTitle(w.appTabSearch, landscape: short),
    );
    final back = circle(
      w.commonBack,
      Icons.arrow_back_ios_new,
      widget.back,
      flat: true,
    );
    return TextFieldTapRegion(
      child: ListenableBuilder(
        listenable: Listenable.merge([focus, widget.controller]),
        builder: (context, _) {
          final filled = widget.controller.text.isNotEmpty;
          final active = focus.hasFocus || filled;
          final editing = compact || (!short && active);
          return TweenAnimationBuilder<double>(
            duration: motion(context, 245),
            curve: Curves.easeOutCubic,
            tween: Tween(end: editing ? 1 : 0),
            child: TextField(
              controller: widget.controller,
              focusNode: focus,
              autocorrect: false,
              keyboardType: TextInputType.text,
              textInputAction: TextInputAction.search,
              inputFormatters: [LengthLimitingTextInputFormatter(100)],
              style: type(
                size,
                color: tones.ink,
                tracking: -.32,
                optical: true,
              ),
              onChanged: widget.edit,
              onSubmitted: widget.submit,
              decoration: InputDecoration(
                filled: true,
                isDense: true,
                hint: searchPrompt(
                  context,
                  width:
                      display.w -
                      (editing
                          ? 164
                          : display.w < 400
                          ? 96
                          : 88),
                  size: size,
                  full: w.librarySearchPlaceholder,
                  medium: w.librarySearchYourLibrary,
                  short: w.appTabSearch,
                ),
                fillColor: tones == Tones.contrast || tones.isDark
                    ? tones.raised
                    : tones.ink.withValues(alpha: .086),
                prefixIcon: WpGlyph(
                  Icons.search,
                  size: short ? 22 : 25,
                  color: tones.ink,
                ),
                prefixIconConstraints: const BoxConstraints(
                  minHeight: 44,
                  minWidth: 44,
                ),
                suffixIcon: filled
                    ? circle(
                        w.notesClearSearch,
                        Icons.cancel,
                        clear,
                        flat: true,
                        tint: short ? tones.secondary : tones.ink,
                      )
                    : null,
                contentPadding: EdgeInsetsDirectional.fromSTEB(
                  0,
                  short ? (editing ? 12 : 19) : 21,
                  14,
                  short ? (editing ? 12 : 19) : 21,
                ),
                border: const OutlineInputBorder(
                  borderSide: BorderSide.none,
                  borderRadius: BorderRadius.all(Radius.circular(40)),
                ),
              ),
            ),
            builder: (context, progress, field) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (progress < 1)
                  ClipRect(
                    child: Align(
                      alignment: Alignment.bottomCenter,
                      heightFactor: 1 - progress,
                      child: Opacity(
                        opacity: (1 - progress * 2).clamp(0, 1),
                        child: Padding(
                          padding: EdgeInsets.only(bottom: short ? 10 : 20),
                          child: Row(
                            children: [
                              if (short && active && !editing) back,
                              Expanded(child: title),
                              widget.account,
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                Row(
                  key: const ValueKey('query'),
                  children: [
                    if (short)
                      ClipRect(
                        child: Align(
                          alignment: AlignmentDirectional.centerStart,
                          widthFactor: progress,
                          child: progress > 0 ? back : const SizedBox.shrink(),
                        ),
                      ),
                    Expanded(child: field!),
                    if (!short && progress > 0)
                      ClipRect(
                        child: Align(
                          alignment: AlignmentDirectional.centerEnd,
                          widthFactor: progress,
                          child: Transform.scale(
                            alignment: AlignmentDirectional.centerEnd,
                            scale: progress,
                            child: Padding(
                              padding: const EdgeInsetsDirectional.only(
                                start: 12,
                              ),
                              child: GlassSurface(
                                child: circle(
                                  w.commonBack,
                                  Icons.close_rounded,
                                  widget.back,
                                  flat: true,
                                  size: 56,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
                gap(
                  short
                      ? keyboard
                            ? 12
                            : 24
                      : 26 - 12 * progress,
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}
