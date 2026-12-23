import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../components.dart';
import '../page_top.dart';

class NoteWorkspace extends StatelessWidget {
  const NoteWorkspace({
    required this.single,
    required this.hideList,
    required this.split,
    required this.toolbar,
    required this.empty,
    required this.browse,
    required this.detail,
    this.held = true,
    this.inset = 6,
    super.key,
  });
  final bool single, split, hideList, held;
  final double inset;
  final Widget toolbar, browse, detail;
  final Widget? empty;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch, short = d.short;
    final side = single
        ? 0.0
        : tv
        ? 16.0
        : short
        ? 14.0
        : d.mobile
        ? 20.0
        : d.narrow
        ? d.inset
        : 40.0;
    final top = PageTop.of(context);
    if (top != null && !single && !split) {
      final padding = EdgeInsets.symmetric(horizontal: side);
      if (empty case final nothing?) {
        return Padding(
          padding: padding,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              top.heading,
              toolbar,
              Expanded(child: nothing),
            ],
          ),
        );
      }
      return Padding(
        padding: padding,
        child: PageTop(
          heading: held
              ? top.heading
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [top.heading, toolbar],
                ),
          held: held
              ? Padding(
                  padding: const EdgeInsets.only(bottom: 8),
                  child: GlassSurface(
                    child: Padding(
                      padding: EdgeInsetsDirectional.only(start: inset, end: 6),
                      child: toolbar,
                    ),
                  ),
                )
              : null,
          child: browse,
        ),
      );
    }
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: tv ? 1920 : 1500),
        child: Padding(
          padding: EdgeInsets.fromLTRB(
            side,
            0,
            side,
            single || short || d.readerChrome
                ? 0
                : tv
                ? 6
                : 32,
          ),
          child: LayoutBuilder(
            builder: (c, box) {
              final small = box.maxHeight < (tv ? 290 : 152);
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (!single && (!small || short && box.maxHeight >= 62)) ...[
                    toolbar,
                    gap(
                      tv
                          ? 22
                          : short
                          ? 4
                          : d.mobile
                          ? 0
                          : 14,
                    ),
                  ],
                  Expanded(
                    child:
                        empty ??
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            if (split && !tv)
                              ExcludeFocus(
                                excluding: hideList,
                                child: Offstage(
                                  offstage: hideList,
                                  child: SizedBox(
                                    width: (box.maxWidth * .33).clamp(
                                      304.0,
                                      396.0,
                                    ),
                                    child: Container(
                                      padding: const EdgeInsets.all(12),
                                      decoration: pane(
                                        radius: 20,
                                        fill: Tones.of(
                                          context,
                                        ).ink.withValues(alpha: .05),
                                      ),
                                      child: browse,
                                    ),
                                  ),
                                ),
                              )
                            else if (!single)
                              Expanded(flex: 94, child: browse),
                            if (split && !hideList)
                              if (tv) gap(52) else gap(32),
                            if (single || split)
                              Expanded(
                                key: const ValueKey('detail'),
                                flex: 123,
                                child: Align(
                                  alignment: Alignment.topCenter,
                                  child: ConstrainedBox(
                                    constraints: BoxConstraints(
                                      maxWidth: tv ? double.infinity : 856,
                                    ),
                                    child: SizedBox.expand(child: detail),
                                  ),
                                ),
                              ),
                          ],
                        ),
                  ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}
