import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/scroll_edge.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';

class PhoneSearchView extends StatefulWidget {
  const PhoneSearchView({
    required this.controller,
    required this.account,
    required this.back,
    required this.edit,
    required this.submit,
    required this.results,
    required this.inset,
    super.key,
  });

  final TextEditingController controller;
  final Widget account, results;
  final double inset;
  final VoidCallback back;
  final ValueChanged<String> edit, submit;

  @override
  State<PhoneSearchView> createState() => _PhoneSearchViewState();
}

class _PhoneSearchViewState extends State<PhoneSearchView> {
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

  TextField _input(
    BuildContext context, {
    required bool editing,
    required bool filled,
  }) {
    final tones = Tones.of(context);
    final display = displayOf(context);
    final short = display.short;
    final size = short || display.w < 400 ? 18.0 : 19.0;
    final w = context.words;
    return TextField(
      controller: widget.controller,
      focusNode: focus,
      autocorrect: false,
      keyboardType: TextInputType.text,
      textInputAction: TextInputAction.search,
      inputFormatters: [LengthLimitingTextInputFormatter(100)],
      style: type(size, color: tones.ink, tracking: -.32, optical: true),
      onChanged: widget.edit,
      onSubmitted: widget.submit,
      decoration: InputDecoration(
        filled: short,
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
    );
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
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
    return ListenableBuilder(
      listenable: Listenable.merge([focus, widget.controller]),
      builder: (context, _) {
        final filled = widget.controller.text.isNotEmpty;
        final active = focus.hasFocus || filled;
        final editing = compact || (!short && active);
        return TweenAnimationBuilder<double>(
          duration: motion(context, 245),
          curve: Curves.easeOutCubic,
          tween: Tween(end: editing ? 1 : 0),
          child: _input(context, editing: editing, filled: filled),
          builder: (context, progress, field) {
            final heading = progress == 1
                ? const SizedBox.shrink()
                : Align(
                    alignment: short
                        ? Alignment.bottomCenter
                        : Alignment.center,
                    heightFactor: 1 - progress,
                    child: Opacity(
                      opacity: (1 - progress * 2).clamp(0, 1),
                      child: Padding(
                        padding: EdgeInsets.fromLTRB(
                          widget.inset,
                          8,
                          widget.inset,
                          short ? 2 : 12,
                        ),
                        child: Row(
                          children: [
                            if (short && active && !editing) back,
                            Expanded(child: title),
                            widget.account,
                          ],
                        ),
                      ),
                    ),
                  );
            final query = Padding(
              padding: EdgeInsets.fromLTRB(
                widget.inset,
                8,
                widget.inset,
                short ? (keyboard ? 12 : 24) : 26 - 12 * progress,
              ),
              child: TextFieldTapRegion(
                child: Row(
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
                    Expanded(
                      child: short ? field! : GlassSurface(child: field!),
                    ),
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
              ),
            );
            return CustomScrollView(
              clipBehavior: short ? Clip.hardEdge : Clip.none,
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              slivers: [
                if (short) ...[
                  SliverToBoxAdapter(child: ClipRect(child: heading)),
                  SliverToBoxAdapter(child: query),
                ] else ...[
                  SliverLayoutBuilder(
                    builder: (context, constraints) {
                      final visibility = (1 - constraints.scrollOffset / 44)
                          .clamp(0.0, 1.0);
                      return SliverToBoxAdapter(
                        child: ExcludeFocus(
                          excluding: visibility == 0 || editing,
                          child: IgnorePointer(
                            ignoring: visibility == 0 || editing,
                            child: Opacity(opacity: visibility, child: heading),
                          ),
                        ),
                      );
                    },
                  ),
                  _PinnedQuery(child: query),
                ],
                widget.results,
                SliverToBoxAdapter(
                  child: SizedBox(
                    height: PhoneChrome.clearanceOf(context) + 20,
                  ),
                ),
              ],
            );
          },
        );
      },
    );
  }
}

class _PinnedQuery extends StatelessWidget {
  const _PinnedQuery({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final status = MediaQuery.paddingOf(Navigator.of(context).context).top;
    return SliverLayoutBuilder(
      builder: (context, constraints) => PinnedHeaderSliver(
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned.fill(
              top: -status,
              child: ScrollEdge(
                top: true,
                shade: .52,
                strength: (constraints.scrollOffset / 32).clamp(0.0, 1.0),
              ),
            ),
            child,
          ],
        ),
      ),
    );
  }
}
