import { describe, expect, it } from 'vitest';
import { fill } from './fill';

describe('fill', () => {
  it('puts the variables and leaves the missing ones as written', () => {
    expect(fill('Image {n} of {total}', { n: 2, total: 5 })).toBe('Image 2 of 5');
    expect(fill('Image {n} of {total}', { n: 2 })).toBe('Image 2 of {total}');
  });

  it('picks singular or plural from the number', () => {
    expect(fill('{n} {n:item|items}', { n: 1 })).toBe('1 item');
    expect(fill('{n} {n:item|items}', { n: 3 })).toBe('3 items');
    expect(fill('{n} {n:item|items}', { n: 0 })).toBe('0 items');
  });
});
