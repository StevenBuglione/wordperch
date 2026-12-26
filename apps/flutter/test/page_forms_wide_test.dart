import 'package:flutter/widgets.dart';

import 'support/page_tops.dart';

void main() => checkPageTops(
  const Size(1024, 600),
  only: const {
    'Export',
    'Finish your WordPerch account',
    'Save the recovery code',
    'Finish an account on opening',
    'Setup',
  },
);
