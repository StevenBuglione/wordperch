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
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Offstage(
                offstage: compact,
                child: Row(
                  children: [
                    AnimatedSize(
                      duration: motion(context, 220),
                      curve: Curves.easeOutCubic,
                      alignment: AlignmentDirectional.centerStart,
                      child: active ? back : const SizedBox.shrink(),
                    ),
                    Expanded(child: title),
                    widget.account,
                  ],
                ),
              ),
              gap(
                compact
                    ? 0
                    : short
                    ? 10
                    : 16,
              ),
              Row(
                children: [
                  if (compact) back,
                  Expanded(
                    child: TextField(
                      controller: widget.controller,
                      focusNode: focus,
                      autocorrect: false,
                      keyboardType: TextInputType.text,
                      textInputAction: TextInputAction.search,
                      inputFormatters: [LengthLimitingTextInputFormatter(100)],
                      style: type(
                        18,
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
                          width: display.w - 96,
                          size: 18,
                          full: w.librarySearchPlaceholder,
                          medium: w.librarySearchYourLibrary,
                          short: w.appTabSearch,
                        ),
                        fillColor: tones == Tones.contrast || tones.isDark
                            ? tones.raised
                            : tones.ink.withValues(alpha: .086),
                        prefixIcon: WpGlyph(
                          Icons.search,
                          size: 22,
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
                                tint: tones.secondary,
                              )
                            : null,
                        contentPadding: EdgeInsetsDirectional.fromSTEB(
                          0,
                          compact ? 11 : 19,
                          14,
                          compact ? 11 : 19,
                        ),
                        border: const OutlineInputBorder(
                          borderSide: BorderSide.none,
                          borderRadius: BorderRadius.all(Radius.circular(40)),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ],
          );
        },
      ),
    );
  }
}
