import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/faded_glass.dart';
import '../../ui/top_middle.dart';
import '../../ui/top_row.dart';
import '../i18n/language.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../wide/column.dart';
import 'find_field.dart';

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

  Widget _input(
    BuildContext context, {
    required bool editing,
    required bool filled,
  }) {
    final display = displayOf(context);
    final w = context.words;
    return Semantics(
      container: true,
      label: filled ? w.librarySearchPlaceholder : null,
      child: TextField(
        controller: widget.controller,
        focusNode: focus,
        autocorrect: false,
        keyboardType: TextInputType.text,
        textInputAction: TextInputAction.search,
        inputFormatters: [LengthLimitingTextInputFormatter(100)],
        style: searchType(context),
        onChanged: widget.edit,
        onSubmitted: widget.submit,
        decoration: searchLook(
          context,
          hint: searchPrompt(
            context,
            width:
                display.w -
                (editing
                    ? 164
                    : display.w < 400
                    ? 96
                    : 88),
            size: 17,
            full: w.librarySearchPlaceholder,
            medium: w.librarySearchYourLibrary,
            short: w.appTabSearch,
          ),
          clear: filled ? clear : null,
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
                      constraints: BoxConstraints(
                        maxWidth: WideColumn.talk(
                          MediaQuery.sizeOf(context).width,
                        ),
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

    final title = Semantics(
      header: true,
      child: PhoneTitle(w.appTabSearch, landscape: short),
    );

    if (display.abreast) return _wide(context);
    return ListenableBuilder(
      listenable: Listenable.merge([focus, widget.controller]),
      builder: (context, _) {
        final filled = widget.controller.text.isNotEmpty;
        final active = focus.hasFocus || filled;
        final editing = active;
        return TweenAnimationBuilder<double>(
          duration: motion(context, 245),
          curve: Curves.easeOutCubic,
          tween: Tween(end: editing ? 1 : 0),
          child: _input(context, editing: editing, filled: filled),
          builder: (context, progress, field) {
            final heading = progress == 1
                ? const SizedBox.shrink()
                : Align(
                    heightFactor: 1 - progress,
                    child: BesideGlass(
                      Opacity(
                        opacity: (1 - progress * 2).clamp(0, 1),
                        child: Padding(
                          padding: EdgeInsets.fromLTRB(
                            widget.inset,
                            8,
                            widget.inset,
                            12,
                          ),
                          child: Row(
                            spacing: 10,
                            children: [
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
                20 - 8 * progress,
              ),
              child: TextFieldTapRegion(
                child: Row(
                  key: const ValueKey('query'),
                  children: [
                    Expanded(child: GlassSurface(child: field!)),
                    if (progress > 0)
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
              heading: ExcludeFocus(
                excluding: editing,
                child: IgnorePointer(ignoring: editing, child: heading),
              ),
              held: query,
              (context, status) => CustomScrollView(
                clipBehavior: Clip.none,
                keyboardDismissBehavior:
                    ScrollViewKeyboardDismissBehavior.onDrag,
                slivers: [
                  if (status > 0)
                    SliverToBoxAdapter(child: SizedBox(height: status)),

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
