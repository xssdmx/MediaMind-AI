import React from 'react';

export const MediaGridSkeleton: React.FC = () => (
  <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3">
    {Array.from({ length: 18 }).map((_, i) => (
      <div
        key={i}
        className="aspect-square rounded-[18px] shimmer"
        style={{ animationDelay: `${i * 50}ms` }}
      />
    ))}
  </div>
);

export const SearchResultsSkeleton: React.FC = () => (
  <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
    {Array.from({ length: 12 }).map((_, i) => (
      <div
        key={i}
        className="aspect-video rounded-[18px] shimmer"
        style={{ animationDelay: `${i * 80}ms` }}
      />
    ))}
  </div>
);
