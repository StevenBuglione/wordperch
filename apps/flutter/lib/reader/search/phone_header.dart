import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/faded_glass.dart';
import '../../ui/top_middle.dart';
import '../../ui/top_row.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../wide/column.dart';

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
  final Widget? account;
  final Widget results;
  final double inset;
  final VoidCallback back;
  final ValueChanged<String> edit, submit;

  @override
  State<PhoneSearchView> createState() => _PhoneSearchViewState();
}

class _PhoneSearchViewState extends State<PhoneSearchView> {
  final focus = FocusNode();

  @override
  void initState() {
    super.initState();
    if (heldScreen()) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && displayOf(context).roomy) focus.requestFocus();
    });
  }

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
    final size = short ? 18.0 : 17.0;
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
          size: short ? 22 : 20,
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
          short ? (editing ? 12 : 19) : 11,
          14,
          short ? (editing ? 12 : 19) : 11,
        ),
        border: const OutlineInputBorder(
          borderSide: BorderSide.none,
          borderRadius: BorderRadius.all(Radius.circular(40)),
        ),
      ),
    );
  }

  void _escape() => widget.controller.text.isEmpty ? widget.back() : clear();

  Widget _wide(BuildContext context) {
    final account = widget.account;
    final under = TopMiddle.of(context) > 0;
    final side = WideColumn.side(context);
    final field = CallbackShortcuts(
      bindings: {const SingleActivator(LogicalKeyboardKey.escape): _escape},
      child: ListenableBuilder(
        listenable: widget.controller,
        builder: (context, _) => GlassSurface(
          child: _input(
            context,
            editing: false,
            filled: widget.controller.text.isNotEmpty,
          ),
        ),
      ),
    );
    return ReachTop(
      heading: Padding(
        padding: EdgeInsets.fromLTRB(side, 6, side, 14),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.end,
          spacing: 12,
          children: [
            if (under) SizedBox(height: TopRow.least, child: account),
            Row(
              spacing: 16,
              children: [
                Expanded(
                  child: Align(
                    alignment: AlignmentDirectional.centerStart,
                    heightFactor: 1,
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(
                        maxWidth: WideColumn.words,
                      ),
                      child: field,
                    ),
                  ),
                ),
                if (!under) ?account,
              ],
            ),
          ],
        ),
      ),
      (context, status) => CustomScrollView(
        clipBehavior: Clip.none,
        slivers: [
          SliverToBoxAdapter(child: SizedBox(height: status + 10)),
          ...WideColumn.slivers(context, [
            widget.results,
          ], most: WideColumn.whole),
          SliverToBoxAdapter(
            child: SizedBox(height: PhoneChrome.clearanceOf(context) + 20),
          ),
        ],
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
    if (display.roomy) return _wide(context);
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
                    child: BesideGlass(
                      Opacity(
                        opacity: (1 - progress * 2).clamp(0, 1),
                        child: Padding(
                          padding: EdgeInsets.fromLTRB(
                            widget.inset,
                            8,
                            widget.inset,
                            short ? 2 : 12,
                          ),
                          child: Row(
                            spacing: 10,
                            children: [
                              if (short && active && !editing) back,
                              Expanded(child: title),
                              ?widget.account,
                            ],
                          ),
                        ),
                      ),
                    ),
                  );
            final query = Padding(
              padding: EdgeInsets.fromLTRB(
                widget.inset,
                8,
                widget.inset,
                short ? (keyboard ? 12 : 24) : 20 - 8 * progress,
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
                        clipBehavior: progress < 1 ? Clip.hardEdge : Clip.none,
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
            return ReachTop(
              heading: short
                  ? null
                  : ExcludeFocus(
                      excluding: editing,
                      child: IgnorePointer(ignoring: editing, child: heading),
                    ),
              held: short ? null : query,
              (context, status) => CustomScrollView(
                clipBehavior: short ? Clip.hardEdge : Clip.none,
                keyboardDismissBehavior:
                    ScrollViewKeyboardDismissBehavior.onDrag,
                slivers: [
                  if (status > 0)
                    SliverToBoxAdapter(child: SizedBox(height: status)),
                  if (short) ...[
                    SliverToBoxAdapter(child: ClipRect(child: heading)),
                    SliverToBoxAdapter(child: query),
                  ],
                  widget.results,
                  SliverToBoxAdapter(
                    child: SizedBox(
                      height: PhoneChrome.clearanceOf(context) + 20,
                    ),
                  ),
                ],
              ),
            );
          },
        );
      },
    );
  }
}
