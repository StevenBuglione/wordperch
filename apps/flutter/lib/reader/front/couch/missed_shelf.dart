import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/button.dart';
import '../../components.dart';
import '../../i18n/language.dart';
import 'unreached.dart';

class MissedShelf extends StatelessWidget {
  const MissedShelf(this.api, this.problem, this.retry, {this.node, super.key});
  final Api api;
  final Object? problem;
  final VoidCallback retry;
  final FocusNode? node;

  Widget _unreached() => Focus(
    focusNode: node,
    canRequestFocus: false,
    skipTraversal: true,
    includeSemantics: false,
    child: Unreached(api, retry, first: false),
  );

  static bool enter(FocusNode node) {
    final into = node.descendants
        .where((one) => one.canRequestFocus && !one.skipTraversal)
        .firstOrNull;
    into?.requestFocus();
    return into != null;
  }

  @override
  Widget build(BuildContext context) => SliverToBoxAdapter(
    child: CouchBand(
      child: SizedBox(
        height: 620,
        child: CouchFailure.silent(problem)
            ? _unreached()
            : Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 900),
                    child: text(
                      switch (problem) {
                        final error? => humanError(error),
                        null => context.words.serverNoBooks,
                      },
                      29,
                      color: Tones.of(context).secondary,
                      align: TextAlign.center,
                    ),
                  ),
                  if (problem != null) ...[
                    gap(34),
                    Focus(
                      focusNode: node,
                      canRequestFocus: false,
                      skipTraversal: true,
                      includeSemantics: false,
                      child: CouchButton(
                        context.words.commonTryAgain,
                        Icons.refresh,
                        retry,
                      ),
                    ),
                  ],
                ],
              ),
      ),
    ),
  );
}
