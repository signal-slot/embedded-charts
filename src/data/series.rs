//! Data series implementations for chart data management.

use crate::data::bounds::DataBounds;
use crate::data::point::DataPoint;
use crate::error::{DataError, DataResult};
use heapless::Vec;

/// Memory-efficient iterator for StaticDataSeries that uses index-based access
pub struct StaticDataSeriesIter<T, const N: usize> {
    data: heapless::Vec<T, N>,
    index: usize,
}

impl<T: Clone, const N: usize> Iterator for StaticDataSeriesIter<T, N> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index < self.data.len() {
            let item = self.data.get(self.index)?.clone();
            self.index += 1;
            Some(item)
        } else {
            None
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.data.len() - self.index;
        (remaining, Some(remaining))
    }
}

impl<T: Clone, const N: usize> ExactSizeIterator for StaticDataSeriesIter<T, N> {}

/// Reference iterator for StaticDataSeries that yields references to avoid cloning
pub struct StaticDataSeriesRefIter<'a, T> {
    data: &'a [T],
    index: usize,
}

impl<'a, T> Iterator for StaticDataSeriesRefIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index < self.data.len() {
            let item = &self.data[self.index];
            self.index += 1;
            Some(item)
        } else {
            None
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.data.len() - self.index;
        (remaining, Some(remaining))
    }
}

impl<'a, T> ExactSizeIterator for StaticDataSeriesRefIter<'a, T> {}

/// Trait for data series that can be used in charts
pub trait DataSeries {
    /// The type of data points in this series
    type Item: DataPoint;
    /// Iterator type for iterating over data points (cloning)
    type Iter: Iterator<Item = Self::Item>;

    /// Get an iterator over the data points (clones items)
    fn iter(&self) -> Self::Iter;

    /// Get the number of data points in the series
    fn len(&self) -> usize;

    /// Check if the series is empty
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Calculate the bounds of this data series
    fn calculate_bounds(&self) -> DataResult<()> {
        // This is a placeholder - bounds calculation will be implemented
        // in concrete implementations where the types are known
        Ok(())
    }

    /// Get a specific data point by index
    fn get(&self, index: usize) -> Option<Self::Item>;
}

/// Copy the longest prefix of `label` that fits in 32 bytes and ends on a
/// UTF-8 character boundary.
fn truncated_label(label: &str) -> heapless::String<32> {
    let mut string = heapless::String::new();
    let mut end = label.len().min(string.capacity());
    while !label.is_char_boundary(end) {
        end -= 1;
    }
    // At most `capacity()` bytes, so this cannot fail.
    let _ = string.push_str(&label[..end]);
    string
}

/// A static data series with compile-time capacity bounds
#[derive(Debug, Clone)]
pub struct StaticDataSeries<T, const N: usize>
where
    T: DataPoint,
{
    data: Vec<T, N>,
    label: Option<heapless::String<32>>,
}

impl<T, const N: usize> StaticDataSeries<T, N>
where
    T: DataPoint,
{
    /// Create a new empty static data series
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            label: None,
        }
    }

    /// Create a new static data series with a label.
    ///
    /// Labels hold at most 32 bytes of UTF-8; a longer `label` is truncated at
    /// a character boundary, as by [`set_label`](Self::set_label).
    pub fn with_label(label: &str) -> Self {
        let mut series = Self::new();
        series.set_label(label);
        series
    }

    /// Set the label for this series, replacing any existing one.
    ///
    /// Labels hold at most 32 bytes of UTF-8. A longer `label` is truncated
    /// to its longest prefix of at most 32 bytes that ends on a character
    /// boundary, so a multi-byte character across the limit is dropped whole.
    pub fn set_label(&mut self, label: &str) {
        self.label = Some(truncated_label(label));
    }

    /// Get the label for this series
    pub fn label(&self) -> Option<&str> {
        self.label.as_ref().map(|s| s.as_str())
    }

    /// Add a data point to the series
    pub fn push(&mut self, point: T) -> DataResult<()> {
        self.data.push(point).map_err(|_| DataError::BufferFull)
    }

    /// Add multiple data points from an iterator
    pub fn extend<I>(&mut self, points: I) -> DataResult<()>
    where
        I: IntoIterator<Item = T>,
    {
        for point in points {
            self.push(point)?;
        }
        Ok(())
    }

    /// Add data points from a slice of tuples
    pub fn from_tuples(tuples: &[(T::X, T::Y)]) -> DataResult<Self>
    where
        T: DataPoint,
    {
        let mut series = Self::new();
        for &(x, y) in tuples {
            series.push(T::new(x, y))?;
        }
        Ok(series)
    }

    /// Clear all data points
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Clear the data and the label in place (same state as `new()`)
    #[cfg(feature = "animations")]
    pub(crate) fn reset(&mut self) {
        self.data.clear();
        self.label = None;
    }

    /// Get the capacity of this series
    pub fn capacity(&self) -> usize {
        N
    }

    /// Get the remaining capacity
    pub fn remaining_capacity(&self) -> usize {
        N - self.data.len()
    }

    /// Check if the series is at capacity
    pub fn is_full(&self) -> bool {
        self.data.len() == N
    }

    /// Get a slice of all data points
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Sort the data points by X coordinate
    pub fn sort_by_x(&mut self)
    where
        T::X: Ord,
        T: Clone,
    {
        // Use efficient insertion sort for small arrays, or merge sort for larger ones
        if self.data.len() <= 16 {
            self.insertion_sort_by_x();
        } else {
            self.merge_sort_by_x();
        }
    }

    /// Insertion sort by X coordinate (efficient for small arrays)
    fn insertion_sort_by_x(&mut self)
    where
        T::X: Ord,
        T: Clone,
    {
        for i in 1..self.data.len() {
            let key = self.data[i];
            let mut j = i;

            while j > 0 && self.data[j - 1].x() > key.x() {
                self.data[j] = self.data[j - 1];
                j -= 1;
            }
            self.data[j] = key;
        }
    }

    /// Stable in-place merge sort by X coordinate (no scratch buffer)
    fn merge_sort_by_x(&mut self)
    where
        T::X: Ord,
        T: Clone,
    {
        let len = self.data.len();
        merge_sort_in_place(&mut self.data[..len], &|p: &T| p.x());
    }

    /// Sort the data points by Y coordinate
    pub fn sort_by_y(&mut self)
    where
        T::Y: Ord,
        T: Clone,
    {
        // Use efficient insertion sort for small arrays, or merge sort for larger ones
        if self.data.len() <= 16 {
            self.insertion_sort_by_y();
        } else {
            self.merge_sort_by_y();
        }
    }

    /// Insertion sort by Y coordinate (efficient for small arrays)
    fn insertion_sort_by_y(&mut self)
    where
        T::Y: Ord,
        T: Clone,
    {
        for i in 1..self.data.len() {
            let key = self.data[i];
            let mut j = i;

            while j > 0 && self.data[j - 1].y() > key.y() {
                self.data[j] = self.data[j - 1];
                j -= 1;
            }
            self.data[j] = key;
        }
    }

    /// Stable in-place merge sort by Y coordinate (no scratch buffer)
    fn merge_sort_by_y(&mut self)
    where
        T::Y: Ord,
        T: Clone,
    {
        let len = self.data.len();
        merge_sort_in_place(&mut self.data[..len], &|p: &T| p.y());
    }
}

/// Stable merge sort that needs no scratch buffer: halves are sorted
/// recursively and merged by binary-search + rotation (O(n log² n) moves,
/// O(log n) stack).
fn merge_sort_in_place<T, K: Ord>(data: &mut [T], key: &impl Fn(&T) -> K) {
    let len = data.len();
    if len <= 1 {
        return;
    }
    let mid = len / 2;
    merge_sort_in_place(&mut data[..mid], key);
    merge_sort_in_place(&mut data[mid..], key);
    merge_in_place(data, mid, key);
}

/// Merge the sorted runs `data[..mid]` and `data[mid..]` stably in place.
fn merge_in_place<T, K: Ord>(data: &mut [T], mid: usize, key: &impl Fn(&T) -> K) {
    let len = data.len();
    if mid == 0 || mid == len {
        return;
    }
    if len == 2 {
        if key(&data[1]) < key(&data[0]) {
            data.swap(0, 1);
        }
        return;
    }
    let (cut1, cut2);
    if mid > len - mid {
        cut1 = mid / 2;
        let pivot = key(&data[cut1]);
        // first right element with key >= pivot (equal right elements stay after)
        cut2 = mid + data[mid..].partition_point(|e| key(e) < pivot);
    } else {
        cut2 = mid + (len - mid) / 2;
        let pivot = key(&data[cut2]);
        // first left element with key > pivot (equal left elements stay before)
        cut1 = data[..mid].partition_point(|e| key(e) <= pivot);
    }
    data[cut1..cut2].rotate_left(mid - cut1);
    let new_mid = cut1 + (cut2 - mid);
    merge_in_place(&mut data[..new_mid], cut1, key);
    merge_in_place(&mut data[new_mid..], cut2 - new_mid, key);
}

impl<T, const N: usize> Default for StaticDataSeries<T, N>
where
    T: DataPoint,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> StaticDataSeries<T, N>
where
    T: DataPoint + Clone,
{
    /// Get a zero-copy reference iterator (recommended for performance)
    pub fn iter_ref(&self) -> StaticDataSeriesRefIter<'_, T> {
        StaticDataSeriesRefIter {
            data: self.data.as_slice(),
            index: 0,
        }
    }

    /// Get the underlying data as a slice (zero-copy access)
    pub fn data(&self) -> &[T] {
        self.data.as_slice()
    }

    /// Get an iterator over the data points, yielding copies of the points.
    ///
    /// The iterator borrows the series: it holds a slice iterator (two
    /// pointers), not a copy of the backing storage. This inherent method takes
    /// precedence over [`DataSeries::iter`] when it is called on a
    /// `StaticDataSeries` (or a reference to one), so chart draw paths do not
    /// put a copy of the whole series on the stack. Generic code that goes
    /// through `DataSeries::iter` still gets the owning
    /// [`StaticDataSeriesIter`].
    pub fn iter(&self) -> core::iter::Copied<core::slice::Iter<'_, T>> {
        self.data.iter().copied()
    }
}

impl<T, const N: usize> DataSeries for StaticDataSeries<T, N>
where
    T: DataPoint + Clone,
{
    type Item = T;
    type Iter = StaticDataSeriesIter<T, N>;

    fn iter(&self) -> Self::Iter {
        // Note: The trait's `Iter` type cannot borrow from `self`, so this
        // copies the data vector. Calls on a concrete `StaticDataSeries` use
        // the inherent, borrowing `StaticDataSeries::iter` instead; generic
        // code should prefer `data()` or `iter_ref()` where it can.
        StaticDataSeriesIter {
            data: self.data.clone(),
            index: 0,
        }
    }

    fn len(&self) -> usize {
        self.data.len()
    }

    fn get(&self, index: usize) -> Option<Self::Item> {
        self.data.get(index).copied()
    }
}

impl<T, const N: usize> StaticDataSeries<T, N>
where
    T: DataPoint + Clone,
    T::X: PartialOrd + Copy,
    T::Y: PartialOrd + Copy,
{
    /// Get the bounds of this data series
    pub fn bounds(&self) -> DataResult<crate::data::bounds::DataBounds<T::X, T::Y>> {
        use crate::data::bounds::calculate_bounds;
        calculate_bounds(self.data.iter().copied())
    }
}

/// A multi-series container for holding multiple data series
#[derive(Debug, Clone)]
pub struct MultiSeries<T, const SERIES: usize, const POINTS: usize>
where
    T: DataPoint,
{
    series: Vec<StaticDataSeries<T, POINTS>, SERIES>,
}

impl<T, const SERIES: usize, const POINTS: usize> MultiSeries<T, SERIES, POINTS>
where
    T: DataPoint,
{
    /// Create a new empty multi-series container
    pub fn new() -> Self {
        Self { series: Vec::new() }
    }

    /// Add a new data series
    pub fn add_series(&mut self, series: StaticDataSeries<T, POINTS>) -> DataResult<usize> {
        let index = self.series.len();
        self.series
            .push(series)
            .map_err(|_| DataError::BufferFull)?;
        Ok(index)
    }

    /// Add an empty series in place and return a mutable reference to it.
    ///
    /// Same state, index and [`DataError::BufferFull`] behaviour as
    /// [`add_series`](Self::add_series) with an empty series, but the series
    /// is never built on the caller's stack and moved in. Its index is
    /// `series_count() - 1` after the call.
    ///
    /// An empty `label` leaves the series unlabelled. Labels hold at most 32
    /// bytes of UTF-8; a longer one is truncated at a character boundary, as by
    /// [`StaticDataSeries::set_label`].
    pub fn push_series(&mut self, label: &str) -> DataResult<&mut StaticDataSeries<T, POINTS>> {
        if self.series.is_full() {
            return Err(DataError::BufferFull);
        }
        let mut series = StaticDataSeries::new();
        if !label.is_empty() {
            series.set_label(label);
        }
        self.series
            .push(series)
            .map_err(|_| DataError::BufferFull)?;
        let last = self.series.len() - 1;
        Ok(&mut self.series[last])
    }

    /// Get a reference to a series by index
    pub fn get_series(&self, index: usize) -> Option<&StaticDataSeries<T, POINTS>> {
        self.series.get(index)
    }

    /// Get a mutable reference to a series by index
    pub fn get_series_mut(&mut self, index: usize) -> Option<&mut StaticDataSeries<T, POINTS>> {
        self.series.get_mut(index)
    }

    /// Get the number of series
    pub fn series_count(&self) -> usize {
        self.series.len()
    }

    /// Check if there are no series
    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    /// Get an iterator over all series
    pub fn iter_series(&self) -> core::slice::Iter<'_, StaticDataSeries<T, POINTS>> {
        self.series.iter()
    }

    /// Calculate combined bounds for all series
    ///
    /// Series without a usable point (empty, or only points with a NaN
    /// coordinate) are skipped. Returns [`DataError::InsufficientData`] only
    /// if no series has one.
    pub fn combined_bounds(&self) -> DataResult<DataBounds<T::X, T::Y>>
    where
        T: DataPoint + Clone,
        T::X: PartialOrd + Copy,
        T::Y: PartialOrd + Copy,
    {
        let mut combined: Option<DataBounds<T::X, T::Y>> = None;

        for series in &self.series {
            match series.bounds() {
                Ok(bounds) => {
                    combined = Some(match combined {
                        Some(previous) => previous.merge(&bounds),
                        None => bounds,
                    });
                }
                // No usable point in this series.
                Err(DataError::InsufficientData) => {}
                Err(error) => return Err(error),
            }
        }

        combined.ok_or(DataError::InsufficientData)
    }

    /// Clear all series
    pub fn clear(&mut self) {
        self.series.clear();
    }
}

impl<T, const SERIES: usize, const POINTS: usize> Default for MultiSeries<T, SERIES, POINTS>
where
    T: DataPoint,
{
    fn default() -> Self {
        Self::new()
    }
}

/// A sliding window data series for real-time data
#[cfg(feature = "animations")]
#[derive(Debug, Clone)]
pub struct SlidingWindowSeries<T, const N: usize>
where
    T: DataPoint + Copy,
{
    /// Occupied slots only; `len()` is the point count. Once full, `head`
    /// is the next slot to overwrite (and the oldest point); before that it
    /// equals `len()`.
    buffer: heapless::Vec<T, N>,
    head: usize,
    label: Option<heapless::String<32>>,
}

#[cfg(feature = "animations")]
impl<T, const N: usize> SlidingWindowSeries<T, N>
where
    T: DataPoint + Copy,
{
    /// Create a new sliding window series
    pub fn new() -> Self {
        Self {
            buffer: heapless::Vec::new(),
            head: 0,
            label: None,
        }
    }

    /// Create a new sliding window series with a label.
    ///
    /// Labels hold at most 32 bytes of UTF-8; a longer `label` is truncated at
    /// a character boundary, as by [`set_label`](Self::set_label).
    pub fn with_label(label: &str) -> Self {
        let mut series = Self::new();
        series.set_label(label);
        series
    }

    /// Set the label for this series, replacing any existing one.
    ///
    /// Labels hold at most 32 bytes of UTF-8. A longer `label` is truncated
    /// to its longest prefix of at most 32 bytes that ends on a character
    /// boundary, so a multi-byte character across the limit is dropped whole.
    pub fn set_label(&mut self, label: &str) {
        self.label = Some(truncated_label(label));
    }

    /// Get the label for this series
    pub fn label(&self) -> Option<&str> {
        self.label.as_ref().map(|s| s.as_str())
    }

    /// Push a new data point (may overwrite old data)
    pub fn push(&mut self, point: T) {
        if N == 0 {
            return;
        }
        if self.is_full() {
            // Overwrite the oldest point.
            self.buffer[self.head] = point;
        } else {
            // Not full implies buffer.len() < N, so this cannot fail.
            let _ = self.buffer.push(point);
        }
        self.head = (self.head + 1) % N;
    }

    /// Index of the oldest point in `buffer`.
    fn start(&self) -> usize {
        if self.is_full() {
            self.head
        } else {
            0
        }
    }

    /// Get the current number of data points
    pub fn current_len(&self) -> usize {
        self.buffer.len()
    }

    /// Check if the buffer is full
    pub fn is_full(&self) -> bool {
        N != 0 && self.buffer.len() == N
    }

    /// Get the capacity of the sliding window
    pub fn capacity(&self) -> usize {
        N
    }

    /// Clear all data
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.head = 0;
    }

    /// Get an iterator over the current data points in chronological order
    pub fn iter_chronological(&self) -> impl Iterator<Item = T> + '_ {
        let (newer, older) = self.buffer.split_at(self.start());
        older.iter().chain(newer.iter()).copied()
    }

    /// Get an iterator over the current data points in chronological order.
    ///
    /// Same as [`iter_chronological`](Self::iter_chronological): the iterator
    /// borrows the window instead of collecting the points into a buffer. This
    /// inherent method takes precedence over [`DataSeries::iter`] when it is
    /// called on a `SlidingWindowSeries`; generic code that goes through
    /// `DataSeries::iter` still gets an owning iterator.
    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        self.iter_chronological()
    }
}

#[cfg(feature = "animations")]
impl<T, const N: usize> Default for SlidingWindowSeries<T, N>
where
    T: DataPoint + Copy,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "animations")]
impl<T, const N: usize> DataSeries for SlidingWindowSeries<T, N>
where
    T: DataPoint + Copy,
{
    type Item = T;
    type Iter = <heapless::Vec<T, N> as IntoIterator>::IntoIter;

    fn iter(&self) -> Self::Iter {
        // The owning iterator type needs one copy of the window; build it from
        // the two contiguous halves without a per-point loop.
        let (newer, older) = self.buffer.split_at(self.start());
        let mut vec = heapless::Vec::new();
        // Both halves together hold at most N points, so these cannot fail.
        let _ = vec.extend_from_slice(older);
        let _ = vec.extend_from_slice(newer);
        vec.into_iter()
    }

    fn len(&self) -> usize {
        self.current_len()
    }

    fn get(&self, index: usize) -> Option<Self::Item> {
        if index >= self.current_len() {
            return None;
        }

        self.buffer.get((self.start() + index) % N).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::point::Point2D;

    #[test]
    fn test_static_series_creation() {
        let series: StaticDataSeries<Point2D, 10> = StaticDataSeries::new();
        assert_eq!(series.len(), 0);
        assert!(series.is_empty());
        assert_eq!(series.capacity(), 10);
    }

    #[test]
    fn test_static_series_push() {
        let mut series: StaticDataSeries<Point2D, 10> = StaticDataSeries::new();
        let point = Point2D::new(1.0, 2.0);

        series.push(point).unwrap();
        assert_eq!(series.len(), 1);
        assert_eq!(series.get(0), Some(point));
    }

    #[test]
    fn test_static_series_from_tuples() {
        let tuples = [(1.0, 2.0), (3.0, 4.0), (5.0, 6.0)];
        let series: StaticDataSeries<Point2D, 10> = StaticDataSeries::from_tuples(&tuples).unwrap();

        assert_eq!(series.len(), 3);
        assert_eq!(series.get(0), Some(Point2D::new(1.0, 2.0)));
        assert_eq!(series.get(1), Some(Point2D::new(3.0, 4.0)));
        assert_eq!(series.get(2), Some(Point2D::new(5.0, 6.0)));
    }

    #[test]
    fn test_multi_series() {
        let mut multi: MultiSeries<Point2D, 5, 10> = MultiSeries::new();
        let mut series1 = StaticDataSeries::with_label("Series 1");
        series1.push(Point2D::new(1.0, 2.0)).unwrap();

        let index = multi.add_series(series1).unwrap();
        assert_eq!(index, 0);
        assert_eq!(multi.series_count(), 1);

        let retrieved_series = multi.get_series(0).unwrap();
        assert_eq!(retrieved_series.label(), Some("Series 1"));
        assert_eq!(retrieved_series.len(), 1);
    }

    #[cfg(feature = "animations")]
    #[test]
    fn test_sliding_window_series() {
        let mut series: SlidingWindowSeries<Point2D, 3> = SlidingWindowSeries::new();

        series.push(Point2D::new(1.0, 1.0));
        series.push(Point2D::new(2.0, 2.0));
        series.push(Point2D::new(3.0, 3.0));

        assert_eq!(series.current_len(), 3);
        assert!(series.is_full());

        // Push one more to test overwriting
        series.push(Point2D::new(4.0, 4.0));
        assert_eq!(series.current_len(), 3);

        // Check that the oldest point was overwritten
        let points: Vec<Point2D, 3> = series.iter().collect();
        assert_eq!(points.len(), 3);
        assert_eq!(points[0], Point2D::new(2.0, 2.0));
        assert_eq!(points[1], Point2D::new(3.0, 3.0));
        assert_eq!(points[2], Point2D::new(4.0, 4.0));

        // The trait iterator yields the same points as the borrowing one.
        let via_trait: Vec<Point2D, 3> = DataSeries::iter(&series).collect();
        assert_eq!(via_trait, points);
    }

    /// Size of a value's type, for checking what an iterator holds.
    fn size_of_val_type<V>(_: &V) -> usize {
        core::mem::size_of::<V>()
    }

    #[test]
    fn test_static_series_iter_borrows_instead_of_copying() {
        let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for i in 0..32 {
            series.push(Point2D::new(i as f32, (i * 2) as f32)).unwrap();
        }

        // The inherent iter() holds a slice iterator, not the 2 KiB backing Vec.
        let it = series.iter();
        assert!(size_of_val_type(&it) <= 2 * core::mem::size_of::<usize>());
        assert!(core::mem::size_of::<StaticDataSeries<Point2D, 256>>() > 2048);

        // Same items, in the same order, as the trait's owning iterator.
        let mut trait_it = DataSeries::iter(&series);
        for p in series.iter() {
            assert_eq!(Some(p), trait_it.next());
        }
        assert_eq!(trait_it.next(), None);
        assert_eq!(series.iter().len(), 32);

        // Through a reference (as chart draw paths call it) the borrowing
        // inherent method is still picked.
        let r: &StaticDataSeries<Point2D, 256> = &series;
        assert!(size_of_val_type(&r.iter()) <= 2 * core::mem::size_of::<usize>());

        let b = series.bounds().unwrap();
        assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (0.0, 31.0, 0.0, 62.0));
    }
}
