# Product

## Register

product

## Users

中文 Windows 用户，在本地查找、编辑五笔/小鹤码表并核对候选顺序。词条列表是主要工作区域。

## Product Purpose

保留 WubiLex 原能力，提供可逆的词库管理；输入源只读，普通编辑使用独立工作副本。

## Brand Personality

沿用既有中文原生桌面工具风格。本轮用户明确要求按钮少而清晰、减少顶部占用；不重做品牌或主题。

## Anti-references

避免常驻多排工具按钮、空选状态下成排禁用按钮、重复说明挤占词条列表。

## Design Principles

- 查询和列表优先，常用搜索常驻。
- 次要筛选和批量操作渐进展开，保持功能可发现。
- 生效的筛选可见且可清除，不能因收起选项隐藏筛选状态。
- 显示布局不改变候选、权重、保存或草稿保护语义。

## Accessibility & Inclusion

沿用系统中文字体和带文字的原生控件，保留键盘操作与焦点。已有 eframe accesskit 支持；本轮未要求新的无障碍认证或装饰动画。

## Implementation Context

Rust egui/eframe 原生界面，不使用浏览器 live 模式。开发阶段实现与验证；只有用户明确要求打包/发布才生成便携包。
