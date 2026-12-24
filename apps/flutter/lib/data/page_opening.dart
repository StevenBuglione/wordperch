abstract interface class PageOpening {
  double get clock;
  bool tries(String step);
  void warmed(String step, int milliseconds);
  Future<void> finish();
}
