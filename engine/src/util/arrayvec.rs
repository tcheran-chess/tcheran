use std::{mem::MaybeUninit, ops::Index};

#[derive(Debug, Clone, Copy)]
pub struct ArrayVec<T: Copy, const N: usize> {
    data: [MaybeUninit<T>; N],
    len: usize,
}

impl<T: Copy, const N: usize> ArrayVec<T, N> {
    pub const fn new() -> Self {
        Self {
            data: [const { MaybeUninit::uninit() }; N],
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, index: usize) -> &T {
        debug_assert!(index < self.len);

        unsafe { self.data.get_unchecked(index).assume_init_ref() }
    }

    pub fn push(&mut self, value: T) {
        debug_assert!(self.len < N);

        unsafe {
            self.data.get_unchecked_mut(self.len).as_mut_ptr().write(value);
        };

        self.len += 1;
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn swap_remove(&mut self, idx: usize) -> T {
        unsafe {
            let value = self.data.get_unchecked(idx).assume_init();

            self.len -= 1;
            std::ptr::copy(
                self.data.get_unchecked(self.len).as_ptr(),
                self.data.get_unchecked_mut(idx).as_mut_ptr(),
                1,
            );

            value
        }
    }

    pub fn as_slice(&self) -> &[T] {
        unsafe { std::slice::from_raw_parts(self.data.as_ptr().cast(), self.len) }
    }

    fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { std::slice::from_raw_parts_mut(self.data.as_mut_ptr().cast(), self.len) }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        unsafe { std::slice::from_raw_parts(self.data.as_ptr().cast(), self.len) }.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.as_mut_slice().iter_mut()
    }

    pub fn retain(&mut self, mut f: impl FnMut(&T) -> bool) {
        let mut kept = 0;

        for index in 0..self.len {
            let value = unsafe { self.data.get_unchecked(index).assume_init() };
            if f(&value) {
                self.data[kept].write(value);
                kept += 1;
            }
        }

        self.len = kept;
    }
}

impl<T: Copy, const N: usize> std::iter::FromIterator<T> for ArrayVec<T, N> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut array_vec = Self::new();

        for value in iter {
            array_vec.push(value);
        }

        array_vec
    }
}

impl<'a, T: Copy, const N: usize> IntoIterator for &'a ArrayVec<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T: Copy, const N: usize> IntoIterator for &'a mut ArrayVec<T, N> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<const N: usize, T: Copy> Index<usize> for ArrayVec<T, N> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        unsafe { &*self.data.get_unchecked(index).as_ptr() }
    }
}
