import React from 'react';

/**
 * TailRemote-inspired subtle cursor-tracking radial spotlight card.
 */
export default function SpotlightCard({ children, className = '', ...props }) {
  const handleMove = (e) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    e.currentTarget.style.setProperty('--cw-x', `${x}px`);
    e.currentTarget.style.setProperty('--cw-y', `${y}px`);
    e.currentTarget.style.setProperty('--cw-o', '1');
  };

  const handleLeave = (e) => {
    e.currentTarget.style.setProperty('--cw-o', '0');
  };

  return (
    <div
      onMouseMove={handleMove}
      onMouseLeave={handleLeave}
      className={`tr-card spotlight-card ${className}`}
      {...props}
    >
      {children}
    </div>
  );
}
